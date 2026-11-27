{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    gcc
    pkg-config
  ];

  buildInputs = with pkgs; [
    wayland
    libxkbcommon
    libGL
    libglvnd
  ];

  # winit / Smithay dlopen libwayland-client, libxkbcommon, and libGL at runtime.
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
    wayland
    libxkbcommon
    libGL
    libglvnd
  ]);
}
