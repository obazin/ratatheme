{
  description = "ratatheme — one colour theme, rendered for Rex, Ghostty, Neovim and bat";

  # The toolchain pin lives in rust-projects, not here. Do not add a
  # rust-toolchain.toml: the dev shell materializes the shared one at the
  # project root so rustup and Nix agree, and there is only ever one pin to bump.
  inputs.rust-projects.url = "github:obazin/rust-projects";

  outputs =
    { rust-projects, ... }:
    rust-projects.forEachSystem (
      lib:
      let
        package = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
      in
      lib.mkRustProject {
        name = "ratatheme";
        src = ./.;

        # just runs the recipes.
        extra = [ lib.pkgs.just ];

        pname = "ratatheme";
        version = package.version;

        meta = {
          description = "Edit colour themes in the terminal and sync them to Rex, Ghostty, Neovim and bat";
          license = lib.pkgs.lib.licenses.mit;
          mainProgram = "ratatheme";
        };
      }
    );
}
