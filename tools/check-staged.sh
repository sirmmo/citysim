#!/bin/sh
# Refuses a commit that stages bought art: a kit pack (*.kit, assets/kits/) or the files a pack is
# made from (meshes and textures of the Roman kit, see docs/ROMAN.md). The kit's licence lets it
# ship inside a game, not in a public repository.
# Install once per clone:  git config core.hooksPath tools/hooks
# Run by hand:             sh tools/check-staged.sh [--all]   (--all checks every tracked file)
if [ "$1" = "--all" ]; then files=$(git ls-files); else files=$(git diff --cached --name-only --diff-filter=ACMR); fi
bad=0
IFS='
'
for f in $files; do
  case "$f" in
    *.kit|assets/kits/*|dist/*)
      echo "check-staged: $f is a kit pack or a build output: not allowed in git." >&2; bad=1 ;;
    *.fbx|*.FBX|*.glb|*.gltf|*.tga|*.TGA|*.unitypackage|*.prefab|*.mat)
      echo "check-staged: $f looks like a file of a bought kit (docs/ROMAN.md)." >&2; bad=1 ;;
  esac
  if echo "$f" | grep -Eiq 'Quantum Theory|Rome- Fantasy Pack|rome-fantasy-pack'; then
    echo "check-staged: $f is named after the Roman kit." >&2; bad=1
  fi
done
[ $bad -eq 0 ] || { echo "Unstage those files (git restore --staged <file>). The kit goes into dist/kits/roman.kit, built by tools/roman-pack.py." >&2; exit 1; }
exit 0
