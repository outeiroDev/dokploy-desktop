{
  description = "dokploy-desk: cliente desktop de Dokploy con GPUI";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs = { nixpkgs, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (s: f nixpkgs.legacyPackages.${s});
    in {
      devShells = forAll (pkgs:
        let
          # Bibliotecas que GPUI carga en tempo de execución (dlopen).
          runtimeLibs = with pkgs; [
            vulkan-loader wayland libxkbcommon libx11 libxcb libxcursor libxi libxrandr
            fontconfig freetype
          ];
        in {
          default = pkgs.mkShell {
            packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer pkg-config ];
            buildInputs = runtimeLibs;
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
          };
        });
    };
}
