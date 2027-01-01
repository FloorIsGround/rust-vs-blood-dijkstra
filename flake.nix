{
  description = "Reproducible Rust vs Blood London routing benchmark environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };

      blood = pkgs.stdenvNoCC.mkDerivation rec {
        pname = "blood";
        version = "0.0.22";

        src = pkgs.fetchurl {
          url = "https://github.com/anomalyco/blood/releases/download/v${version}/blood-${version}-linux-x86_64.tar.gz";
          sha256 = "f2189452575967f00d754e8a9c67dc6a915f9d8e8110b65514dcf52547e20b7b";
        };

        dontPatchELF = true;
        dontStrip = true;
        sourceRoot = ".";

        installPhase = ''
          mkdir -p $out/libexec/blood $out/bin
          cp -a ./* $out/libexec/blood/
          cat > $out/bin/blood <<EOF
          #!/bin/sh
          exec ${pkgs.bubblewrap}/bin/bwrap \
            --clearenv \
            --setenv PATH "${pkgs.clang}/bin:${pkgs.lld}/bin:${pkgs.coreutils}/bin" \
            --setenv HOME "\$HOME" \
            --setenv TMPDIR "\''${TMPDIR:-/tmp}" \
            --ro-bind /nix /nix \
            --bind /tmp /tmp \
            --bind "\$PWD" "\$PWD" \
            --symlink ${pkgs.glibc}/lib64 /lib64 \
            --proc /proc \
            --dev /dev \
            --chdir "\$PWD" \
            $out/libexec/blood/blood "\$@"
          EOF
          chmod +x $out/bin/blood
        '';
      };

      pythonEnv = pkgs.python3.withPackages (ps: [
        ps.numpy
        ps.scipy
      ]);
    in
    {
      packages.${system}.blood = blood;

      devShells.${system}.default = pkgs.mkShellNoCC {
        packages = [
          pkgs.pkgsStatic.buildPackages.rustc
          pkgs.pkgsStatic.stdenv.cc
          blood
          pkgs.bubblewrap
          pkgs.time
          pkgs.util-linux
          pkgs.just
          pythonEnv
        ];
      };
    };
}
