#!/bin/sh
set -eu

echo scp >> "$HOME/calls"
[ "$1" = "-oBatchMode=yes" ] && [ "$2" = "-oStrictHostKeyChecking=yes" ] || exit 90
[ "$3" = "-r" ]
shift 3
[ "$FAULT" != upload ]
repo="$HOME/server/git/hello"
[ -d "$repo" ]
while [ "$#" -gt 1 ]; do
    cp -R "$1" "$repo/"
    shift
done
[ "$1" = "me@seed.invalid:git/hello/" ]
[ -f "$repo/HEAD" ]
case "$FAULT" in
    commit|tag)
        tree=$(git -C "$repo" mktree </dev/null)
        commit=$(git -C "$repo" commit-tree "$tree" -m preexisting)
        ref=refs/heads/main
        if [ "$FAULT" = tag ]; then ref=refs/tags/initial; fi
        git -C "$repo" update-ref "$ref" "$commit"
        ;;
esac
