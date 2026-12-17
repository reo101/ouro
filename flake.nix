{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs:
    inputs.flake-parts.lib.mkFlake { inherit inputs; } (
      { config, withSystem, ... }:
      {
        systems = [
          "x86_64-linux"
          "aarch64-linux"
          "aarch64-darwin"
        ];

        flake = {
          nixosModules = {
            ouro =
              {
                config,
                lib,
                pkgs,
                ...
              }:
              {
                options =
                  let
                    inherit (lib) types;
                  in
                  {
                    vpnNamespaces = lib.mkOption {
                      type = types.attrsOf (
                        types.submodule (
                          vpnNamespaceModule@{ name, ... }:
                          {
                            options = {
                              ouro = lib.mkOption {
                                default = { };
                                type = types.submodule (ouroSubmodule: {
                                  options = {
                                    enable = lib.mkEnableOption "ouro module subsystem for vpnNamespaces";
                                    gateway = lib.mkOption {
                                      type = types.str;
                                      default = "10.2.0.1";
                                      description = ''
                                        Gateway IP Address of VPN Subnet.
                                        Use `sudo ip netns exec ${name} bash -c "ip a"` to find out.
                                        For Proton, default is `10.2.0.1`
                                      '';
                                    };
                                    interface = lib.mkOption {
                                      type = types.str;
                                      default = "${name}0";
                                      description = ''
                                        Interface of the VPN connection in the confinement.
                                        Use `sudo ip netns exec ${name} bash -c "ip a"` to find out.
                                        Usually should be `${name}0`, but do double-check it.
                                      '';
                                    };
                                    environmentFile = lib.mkOption {
                                      type = types.nullOr types.externalPath;
                                      default = null;
                                      example = "/run/secrets/ouro";
                                      description = ''
                                        File that sets environment variables for ouro. systemd reads it,
                                        so the values do not go to the Nix store.
                                        For Transmission, set `TR_AUTH=<user>:<password>`, the RPC credentials.
                                        If the service does not require credentials, leave it unset.
                                      '';
                                    };
                                    slskd = lib.mkOption {
                                      default = { };
                                      type = types.submodule {
                                        options = {
                                          enable = lib.mkEnableOption "Soulseek support";
                                        };
                                      };
                                    };
                                    transmission = lib.mkOption {
                                      default = { };
                                      type = types.submodule {
                                        options = {
                                          enable = lib.mkEnableOption "Transmission support";
                                          address = lib.mkOption {
                                            type = types.str;
                                            default = "127.0.0.1:9091";
                                            description = ''
                                              The address and port that ouro will provide to `transmission-remote`
                                              for it to connect to. Can be <IP>:<Port> or just <IP>.
                                            '';
                                          };
                                        };
                                      };
                                    };
                                  };
                                });
                              };
                            };
                          }
                        )
                      );
                    };
                  };
                config =
                  let
                    slskdApiAddress = "127.0.0.1:8000";
                    slskdEnabled = lib.any (
                      vpnNamespaceConfig: vpnNamespaceConfig.ouro.enable && vpnNamespaceConfig.ouro.slskd.enable
                    ) (lib.attrValues config.vpnNamespaces);
                  in
                  {
                    assertions = [
                      {
                        assertion = slskdEnabled -> lib.versionAtLeast config.services.slskd.package.version "0.24.4";
                        message = "ouro needs slskd 0.24.4 or later, which polls the gluetun control server API for the forwarded port.";
                      }
                    ]
                    ++ lib.mapAttrsToList (vpnNamespace: vpnNamespaceConfig: {
                      assertion =
                        vpnNamespaceConfig.ouro.enable
                        -> vpnNamespaceConfig.ouro.slskd.enable != vpnNamespaceConfig.ouro.transmission.enable;
                      message = "vpnNamespaces.${vpnNamespace}.ouro: enable exactly one of `slskd` and `transmission`.";
                    }) config.vpnNamespaces;

                    services.slskd.settings = lib.mkIf slskdEnabled {
                      integrations.vpn = {
                        enabled = true;
                        port_forwarding = true;
                        gluetun.url = "http://${slskdApiAddress}";
                      };
                    };

                    systemd.services = lib.pipe config.vpnNamespaces [
                      # name = { ..., ouro = { STUFF }, ... }
                      (lib.mapAttrs (vpnNamespace: vpnNamespaceConfig: vpnNamespaceConfig.ouro))
                      # name = { STUFF }
                      (lib.filterAttrs (vpnNamespace: ouroConfig: ouroConfig.enable))
                      # name = { enable = true, STUFF }
                      (lib.mapAttrs' (
                        vpnNamespace: ouroConfig:
                        lib.nameValuePair "ouro-${vpnNamespace}" {
                          description = ''
                            Ouro stuff for ${vpnNamespace}
                          '';
                          wantedBy = [ "multi-user.target" ];
                          environment = {
                            # TODO(reo101): toggle with a module option
                            "RUST_LOG" = "debug";
                          };
                          path = [
                            pkgs.iptables
                          ]
                          ++ lib.optionals ouroConfig.transmission.enable [
                            # NOTE: used for `transmission-remote`
                            config.services.transmission.package
                          ];
                          serviceConfig =
                            let
                              ouro = withSystem pkgs.stdenv.hostPlatform.system ({ config, ... }: config.packages.ouro);
                              inherit (ouroConfig)
                                gateway
                                interface
                                ;
                              ouroArgs =
                                if ouroConfig.slskd.enable then
                                  "slskd --listen ${slskdApiAddress}"
                                else
                                  "transmission --address ${ouroConfig.transmission.address}";
                            in
                            {
                              ExecStart = "${lib.getExe ouro} --gateway ${gateway} --vpn-interface ${interface} ${ouroArgs}";
                              EnvironmentFile = lib.mkIf (ouroConfig.environmentFile != null) ouroConfig.environmentFile;
                              Restart = "always";
                            };
                          vpnConfinement = {
                            enable = true;
                            inherit vpnNamespace;
                          };
                        }
                      ))
                    ];
                  };
              };
            default = config.flake.nixosModules.ouro;
          };
        };

        perSystem =
          {
            config,
            self',
            inputs',
            pkgs,
            lib,
            system,
            ...
          }:
          {
            _module.args.pkgs = import inputs.nixpkgs {
              inherit system;
              overlays = [
                inputs.rust-overlay.overlays.default
              ];
            };

            packages = {
              default = pkgs.rustPlatform.buildRustPackage {
                pname = "ouro";
                version = "0.2.0";

                src = lib.fileset.toSource {
                  root = ./.;
                  fileset = lib.fileset.unions [
                    ./src
                    ./Cargo.toml
                    ./Cargo.lock
                  ];
                };

                cargoLock = {
                  lockFile = ./Cargo.lock;
                };

                nativeBuildInputs = with pkgs; [
                  pkg-config
                ];

                meta = {
                  mainProgram = "ouro";
                };
              };

              ouro = self'.packages.default;
            };

            devShells = {
              default = pkgs.mkShell rec {
                buildInputs = with pkgs; [
                  (rust-bin.stable.latest.default.override (oldAttrs: {
                    extensions = (oldAttrs.extensions or [ ]) ++ [
                      "rust-analyzer"
                    ];
                  }))
                  pkg-config
                  clang
                ];

                shellHook = ''
                  export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath buildInputs}"
                '';
              };
            };
          };
      }
    );
}
