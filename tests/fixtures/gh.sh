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
case "$FAULT" in
    no_url) echo "private-token" ;;
    wrong_url) echo "https://github.invalid/test/other" ;;
    multiple_urls)
        echo "https://github.invalid/$name"
        echo "https://github.invalid/other/hello"
        ;;
    *) echo "https://github.invalid/$name" ;;
esac
git remote add origin "git@github.invalid:$name.git"
if [ "$FAULT" = push ]; then
    echo "private-token" >&2
    exit 4
fi
# Match gh's push, including Git's upstream tracking message on stdout.
git -c remote.origin.pushurl="$repo" push --set-upstream origin HEAD
case "$FAULT" in
    extra) git -C "$repo" tag unexpected ;;
    race) mkdir "$HOME/work/hello" ;;
    origin) git remote set-url origin git@github.invalid:test/other.git ;;
esac
