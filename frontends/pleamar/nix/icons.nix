# Material Symbols Rounded without its axes: pleamar sets none, so the two fills the shell draws are two families.
{
  runCommand,
  python3,
  material-symbols,
}:
runCommand "kurashi-pleamar-icons" { nativeBuildInputs = [ (python3.withPackages (p: [ p.fonttools ])) ]; } ''
  mkdir -p $out
  python3 -I ${./icons.py} "${material-symbols}/share/fonts/truetype/MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf" $out
''
