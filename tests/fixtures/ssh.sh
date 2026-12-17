#!/bin/sh
set -eu

# Git adds protocol options before the host and remote command.
while [ "$#" -gt 2 ]; do shift; done
printf 'ssh %s %s\n' "$1" "$2" >> "$HOME/calls"
case "$1 $2" in
    "me@seed.invalid mkdir -m 700 'git/hello'")
        mkdir -m 700 "$HOME/server/git/hello"
        ;;
    "me@seed.invalid git-upload-pack 'git/hello'")
        if [ "$FAULT" = clone ]; then exit 5; fi
        if [ "$FAULT" = dotfile ]; then
            for work in "$HOME"/work/.seed-*/work; do
                touch "$work/.unexpected"
            done
        fi
        if [ "$FAULT" = late ]; then
            for work in "$HOME"/work/.seed-*/work; do
                if [ -f "$work/README.md" ]; then
                    repo="$HOME/server/git/hello"
                    tree=$(git -C "$repo" mktree </dev/null)
                    commit=$(git -C "$repo" commit-tree "$tree" -m concurrent)
                    git -C "$repo" update-ref refs/heads/other "$commit"
                fi
            done
        fi
        exec git upload-pack "$HOME/server/git/hello"
        ;;
    "git@github.invalid git-upload-pack 'test/hello.git'"|"git@github.invalid git-upload-pack 'org/hello.git'")
        exec git upload-pack "$HOME/server/github.git"
        ;;
    *) exit 99 ;;
esac
