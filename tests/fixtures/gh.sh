#!/bin/sh
set -eu

printf 'gh %s\n' "$*" >> "$HOME/calls"
[ "$GH_PROMPT_DISABLED" = 1 ]
[ "$1 $2" = "repo create" ]
[ "$4 $5 $7" = "--source=. --remote=origin --push" ]
[ -d .git ]
[ -f README.md ]
[ -z "$(git ls-tree -r HEAD)" ]
case "$3" in
    hello) name=test/hello ;;
    org/hello) name=org/hello ;;
    *) exit 98 ;;
esac

repo="$HOME/server/github.git"
mkdir "$repo"
git init --quiet --bare --template= "$repo"
echo "https://github.invalid/$name"
git remote add origin "git@github.invalid:$name.git"
if [ "$FAULT" = push ]; then
    echo "private-token" >&2
    exit 4
fi
git push --quiet "$repo" HEAD
case "$FAULT" in
    extra) git -C "$repo" tag unexpected ;;
    race) mkdir "$HOME/work/hello" ;;
    origin) git remote set-url origin git@github.invalid:test/other.git ;;
esac
