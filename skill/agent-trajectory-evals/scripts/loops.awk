# POSIX awk script to detect SK028-R02 (consecutive repeats) and SK028-R03 (A-B-A-B-A-B loops)
BEGIN {
    findings = 0
    invalid = 0
    step_count = 0
    prev_sig = ""
    repeat_count = 0
}

function extract_json(line, key,    pat, pos, rest, val, endpos) {
    pat = "\"" key "\"[[:space:]]*:[[:space:]]*"
    if (match(line, pat)) {
        rest = substr(line, RSTART + RLENGTH)
        if (substr(rest, 1, 1) == "\"") {
            rest = substr(rest, 2)
            endpos = index(rest, "\"")
            if (endpos > 0) {
                return substr(rest, 1, endpos - 1)
            }
        } else {
            if (match(rest, /^[^,}\][:space:]]+/)) {
                return substr(rest, RSTART, RLENGTH)
            }
        }
    }
    return ""
}

{
    raw = $0
    gsub(/^[[:space:]]+|[[:space:]]+$/, "", raw)
    if (raw == "" || raw == "step,tool,args_hash,status") {
        next
    }

    tool = ""
    args_hash = ""
    step_num = ""

    if (substr(raw, 1, 1) == "{") {
        if (substr(raw, length(raw), 1) != "}") {
            printf "%s:%d: ERROR malformed JSON line\n", FILENAME, FNR > "/dev/stderr"
            invalid = 1
            exit 2
        }
        tool = extract_json(raw, "tool")
        if (tool == "") {
            tool = extract_json(raw, "name")
        }
        args_hash = extract_json(raw, "args_hash")
        if (args_hash == "") {
            args_hash = "default"
        }
        step_num = extract_json(raw, "step")
    } else {
        n = split(raw, parts, ",")
        if (n == 4) {
            step_num = parts[1]
            tool = parts[2]
            args_hash = parts[3]
        }
    }

    if (tool == "") {
        printf "%s:%d: ERROR missing tool field\n", FILENAME, FNR > "/dev/stderr"
        invalid = 1
        exit 2
    }

    step_count++
    if (step_num == "") {
        step_num = step_count
    }

    sig = tool ":" args_hash
    hist[step_count] = sig

    if (sig == prev_sig) {
        repeat_count++
        if (repeat_count == 3) {
            printf "%s:%d: SK028-R02 step %s repeated tool %s 3 consecutive times\n", FILENAME, FNR, step_num, tool
            findings++
        }
    } else {
        prev_sig = sig
        repeat_count = 1
    }

    if (step_count >= 6) {
        s1 = hist[step_count - 5]
        s2 = hist[step_count - 4]
        s3 = hist[step_count - 3]
        s4 = hist[step_count - 2]
        s5 = hist[step_count - 1]
        s6 = hist[step_count]
        if (s1 != s2 && s1 == s3 && s3 == s5 && s2 == s4 && s4 == s6) {
            printf "%s:%d: SK028-R03 step %s cyclic loop pattern detected at tool %s\n", FILENAME, FNR, step_num, tool
            findings++
        }
    }
}

END {
    if (invalid != 0) {
        exit 2
    }
    if (findings > 0) {
        exit 1
    }
    exit 0
}
