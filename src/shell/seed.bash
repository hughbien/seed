_seed_complete() {
    local -a words=()
    local i word separator candidate
    for ((i = 0; i < COMP_CWORD; i++)); do
        word=${COMP_WORDS[i]}
        # Bash splits --type=cli and KEY=value into three words. Keep the
        # current value separate so Readline replaces only the part after '='.
        separator=${COMP_WORDS[i+1]-}
        if [[ $separator == = || $separator == := ]] && ((i + 1 < COMP_CWORD)); then
            ((i += 1))
            if ((i + 1 < COMP_CWORD)); then
                ((i += 1))
                word+="${separator}${COMP_WORDS[i]}"
            fi
        fi
        words+=("$word")
    done
    # Bash 3 keeps --type=cli in one word but passes only cli as $2.
    if [[ ${COMP_WORDS[COMP_CWORD]-} == -*="$2" ]]; then
        words+=("${COMP_WORDS[COMP_CWORD]%%=*}")
    fi

    COMPREPLY=()
    while IFS= read -r candidate || [[ -n $candidate ]]; do
        printf -v candidate '%q' "$candidate"
        COMPREPLY+=("$candidate")
    done < <(
        _CLAP_IFS=$'\n' _CLAP_COMPLETE_INDEX=${#words[@]} \
            SEED_COMPLETE=bash seed -- "${words[@]}" "$2"
    )
}
complete -F _seed_complete seed
