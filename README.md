# ouro 🐍🌀

A NAT-PMP port forwarding utility for VPN services that automatically renews port mappings.

## Overview

Ouro(boros) sends recurring NAT-PMP requests to your VPN gateway, automatically renewing port mappings even after timeouts. It's designed as an extension for [Maroka-chan's](https://github.com/Maroka-chan) [VPN-Confinement](https://github.com/Maroka-chan/VPN-Confinement) NixOS module.

This module solves the problem of port forwarding with VPN providers like ProtonVPN that [don't allow manual port selection](https://protonvpn.com/support/port-forwarding-manual-setup) by automatically requesting and configuring ports through NAT-PMP

> [!NOTE]
> Primary testing has been conducted with [ProtonVPN](https://protonvpn.com/), but the module should work with other VPN providers that support NAT-PMP.

## Supported Services

Ouro currently supports automatic port configuration for:

| Service | Implementation |
|---------|----------------|
| [Transmission](https://search.nixos.org/options?channel=unstable&from=0&size=50&sort=relevance&type=packages&query=services.transmission.) | Updates the public port using `transmission-remote` |
| [Slskd](https://search.nixos.org/options?channel=unstable&from=0&size=50&sort=relevance&type=packages&query=services.slskd.) | Serves the port on a [gluetun](https://github.com/qdm12/gluetun)-compatible API, which slskd polls |


## Installation / Usage

Add ouro to your flake.nix inputs:

```nix
inputs = {
  nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  vpn-confinement.url = "github:Maroka-chan/VPN-Confinement";
  ouro = {
    url = "github:reo101/ouro";
    inputs.nixpkgs.follows = "nixpkgs";
  };
};
```

In your existing VPN-Confinement configuration, import the ouro module and add the necessary configuration like so:

> [!IMPORTANT]
> You must enable either Transmission OR Slskd - enabling both simultaneously is not supported.

For Transmission:
```nix
imports = [
  inputs.ouro.nixosModules.default
];

vpnNamespaces = { 
  prtr = {
    enable = true;
    wireguardConfigFile = config.age.secrets."proton1_config".path;

    ouro = {
      enable = true;            # default = false
      gateway = "10.2.0.1";     # default = "10.2.0.1"
      interface = "prtr0";      # default = (vpnNamespace name above) + "0"

      # Configure Transmission support
      transmission = {
        enable = true;          # default = false

        # TODO
        # rpc_file = config.age.secrets."ouro_transmission_creds";

        RPC_USER="USER";        # required
        RPC_PASS="PASS";        # required
      };
    };
  };
};
```

For Slskd:

```nix
imports = [
  inputs.ouro.nixosModules.default
];

vpnNamespaces = { 
  prsl = {
    enable = true;
    wireguardConfigFile = config.age.secrets."proton2_config".path;

    ouro = {
      enable = true;            # default = false
      gateway = "10.2.0.1";     # default = "10.2.0.1"
      interface = "prsl0";      # default = (vpnNamespace name above) + "0"

      # Configure Slskd support
      slskd.enable = true;      # default = false
    };
  };
};

# slskd has to run in the same VPN namespace, to reach ouro on 127.0.0.1:8000
systemd.services.slskd.vpnConfinement = {
  enable = true;
  vpnNamespace = "prsl";
};
```

## How It Works

When ouro receives a new port from the NAT-PMP request:

- For Transmission: Uses `transmission-remote` to update the public-facing port
- For Slskd: Reports the public address and the new port on `GET /v1/publicip/ip` and `GET /v1/portforward`, the two [gluetun control server](https://github.com/qdm12/gluetun-wiki/blob/main/setup/advanced/control-server.md) endpoints that the [slskd VPN integration](https://github.com/slskd/slskd/blob/master/docs/vpn.md) polls. Slskd changes its listen port without a restart. This needs slskd 0.24.4 or later.

The NixOS module sets `services.slskd.settings.integrations.vpn` to point slskd at this API on `127.0.0.1:8000` in the VPN namespace, so slskd has to run in that namespace too.

## TODOs

- [ ] add option to allow loading Transmission RPC credentials from a file
- [ ] add toggle for `RUST_LOG = debug`

## Contribution

Contributions are welcome! Feel free to:

- Submit [Pull Requests](https://github.com/reo101/ouro/pulls)
- Open [Issues](https://github.com/reo101/ouro/issues) for bugs or feature requests

We appreciate your suggestions and improvements to make ouro better.
