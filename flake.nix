{
  description = "Yhteys signed static publications";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      upstream = name: sha256: pkgs.stdenvNoCC.mkDerivation {
        pname = name;
        version = "1.0.0";
        src = pkgs.fetchurl {
          url = "https://github.com/freenet/freenet-core/releases/download/v1.0.0/${name}-x86_64-unknown-linux-musl.tar.gz";
          inherit sha256;
        };
        sourceRoot = ".";
        installPhase = "install -Dm755 ${name} $out/bin/${name}";
      };
      package = pkgs.rustPlatform.buildRustPackage {
        pname = "yhteys";
        version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            ./Cargo.toml ./Cargo.lock ./src ./tests ./specs ./examples/art/yhteys.toml ./examples/aggregator/yhteys.toml
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        meta.mainProgram = "yhteys";
      };
    in {
      packages.${system}.default = package;
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc cargo rustfmt clippy gnumake python3 openssl util-linux iproute2 bubblewrap
          (upstream "freenet" "c4b7d1bda2b5fc06fc01bbea9a247c70bbf64b13c7ea44df81d557377077affc")
          (upstream "fdev" "0e6ab0e18f6cead5db497001f8aad6f51393f63e241cacdf857400ee6659888f")
        ];
      };
    };
}
