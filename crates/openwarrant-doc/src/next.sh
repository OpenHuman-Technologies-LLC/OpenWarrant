#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# OpenWarrant @VERSION@: the next work item, whole, with no install (sh, git, awk).
#   sh work/next           objectives, the spec index, open items, then the next item
#   sh work/next --full    every spec/*.md whole instead of the index
#                          (always, when openwarrant.toml says [next] full = true)
#   sh work/next --doc F   only F: the spec sections it links to, then F
# It cannot see who has taken what; `war next` runs this same script and adds that.
# Written by `war init`; `war init` rewrites it. Edit the work files, not this.
set -eu
full=0 doc=
while [ $# -gt 0 ]; do
  case $1 in
    --full) full=1 ;;
    --doc) doc=${2:?--doc wants a file}; shift ;;
    *) echo "usage: sh work/next [--full] [--doc <file>]" >&2; exit 2 ;;
  esac
  shift
done
work=$(cd "${OW_WORK:-$(dirname "$0")}" && pwd)
root=$(git -C "$work" rev-parse --show-toplevel 2>/dev/null || (cd "$work/.." && pwd))
cd "$root"
wd=${work#"$root"/}
if awk '/^\[/ { t = $0 } t == "[next]" && /^full[ \t]*=[ \t]*true/ { f = 1 } END { exit !f }' openwarrant.toml 2>/dev/null; then
  full=1
fi
taken=${OW_TAKEN:-} mine=" ${OW_MINE:-} "
us=$(printf '\037') # fields are split on the unit separator: tab is IFS white space

# One line per work file: file, id, title, kind, after ids, claimed.
meta() {
  awk -v f="$1" -v us="$us" '
    NR == 1 && $0 == "+++" { h = 1; next }
    h && $0 == "+++" { h = 0; b = 1; next }
    h && /^\[/ { t = 1 }
    h && !t && /^(id|title|kind|after)[ \t]*=/ {
      k = $0; sub(/[ \t]*=.*/, "", k); v = $0; sub(/^[^=]*=[ \t]*/, "", v)
      if (k == "after") gsub(/[]["\047,]/, " ", v); else gsub(/^["\047]|["\047][ \t]*$/, "", v)
      m[k] = v
    }
    b && /^## / { p = (tolower($0) ~ /^## +progress[ \t]*$/); next }
    b && p && /^([-*]|[0-9]+\.) / { last = $0 }
    END {
      c = (tolower(last) ~ /^([-*]|[0-9]+\.) +(\*\*)?done([^a-z]|$)/) ? "claimed" : ""
      printf "%s%s%s%s%s%s%s%s%s%s%s\n", f, us, m["id"], us, m["title"], us, m["kind"], us, m["after"], us, c
    }' "$1"
}

# Work files, oldest first: by the commit that added each, then uncommitted ones.
files() {
  { git log --diff-filter=A --reverse --format= --name-only -- "$wd" 2>/dev/null
    for f in "$wd"/*.md; do echo "$f"; done; } |
    awk -v wd="$wd" '/\.md$/ && index(substr($0, length(wd) + 2), "/") == 0 && !s[$0]++' | while IFS= read -r f; do [ -f "$f" ] && echo "$f"; done
}

slug='function slug(s) { s = tolower(s); sub(/^#+[ \t]*/, "", s); gsub(/[^a-z0-9 _-]/, "", s); gsub(/[ \t]/, "-", s); return s }'

# The spec sections a file links to: spec/<path>.md or spec/<path>.md#<anchor>.
links() {
  awk '{ while (match($0, /spec\/[A-Za-z0-9._\/-]*\.md(#[A-Za-z0-9_-]+)?/)) {
    print substr($0, RSTART, RLENGTH); $0 = substr($0, RSTART + RLENGTH) } }' "$1" | awk '!s[$0]++'
}

section() { # spec/<file>[#anchor]
  file=${1%%#*} anchor=
  case $1 in *'#'*) anchor=${1#*#} ;; esac
  if [ ! -f "$file" ]; then echo "($1: no such file)"; return; fi
  if [ -z "$anchor" ]; then cat "$file"; return; fi
  awk -v want="$anchor" "$slug"'
    /^#+ / { l = match($0, /[^#]/) - 1; if (on && l <= ol) exit; if (!on && slug($0) == want) { on = 1; ol = l } }
    on { print; n++ }
    END { if (!n) print "(" FILENAME "#" want ": no such heading)" }' "$file"
}

# A work file as an agent reads it: empty sections left out, and of
# `## Progress` only the newest entry, with how many came before.
render() {
  awk -v f="$1" '
    { L[NR] = $0 }
    END {
      n = NR; body = 1
      if (L[1] == "+++") for (i = 2; i <= n; i++) if (L[i] == "+++") { body = i + 1; break }
      for (i = 1; i < body; i++) print L[i]
      i = body
      while (i <= n && L[i] !~ /^## /) print L[i++]
      while (i <= n) {
        h = i; j = i + 1
        while (j <= n && L[j] !~ /^## /) j++
        has = 0; for (k = h + 1; k < j; k++) if (L[k] ~ /[^ \t]/) { has = 1; break }
        if (has && tolower(L[h]) ~ /^## +progress[ \t]*$/) {
          c = 0; last = 0
          for (k = h + 1; k < j; k++) if (L[k] ~ /^([-*]|[0-9]+\.) /) { c++; last = k }
          print L[h]
          if (c > 1) printf "(%d earlier %s: see %s)\n", c - 1, (c == 2 ? "entry" : "entries"), f
          for (k = (last ? last : h + 1); k < j; k++) print L[k]
        } else if (has) for (k = h; k < j; k++) print L[k]
        i = j
      }
    }' "$1"
}

spec() { # every spec file, whole
  [ -d spec ] || return 0
  for s in $(find spec -name '*.md' -type f | sort); do echo "== $s"; cat "$s"; echo; done
}

task() { # the spec sections a file links to (or, with --full, all of it), then the file
  if [ "$full" = 0 ]; then
    for l in $(links "$1"); do echo "== $l"; section "$l"; echo; done
  elif [ -n "$doc" ]; then spec
  fi
  echo "== $1"; render "$1"
}

if [ -n "$doc" ]; then task "$doc"; exit 0; fi

all=$(for f in $(files); do meta "$f"; done)
ids=$(printf '%s\n' "$all" | awk -v FS="$us" 'NF { print $2 }')
holder() { for t in $taken; do case $t in "$1="*) echo "${t#*=}"; return 0 ;; esac; done; return 0; }
blocker() { for a in $1; do if printf '%s\n' "$ids" | grep -qx "$a"; then echo "$a"; return 0; fi; done; return 0; }

objectives=$(printf '%s\n' "$all" | awk -v FS="$us" '$4 == "objective" { printf "- %s (%s)\n", $3, $1 }')
if [ -n "$objectives" ]; then echo "Objectives:"; echo "$objectives"; echo; fi

if [ -d spec ]; then
  specs=$(find spec -name '*.md' -type f | sort)
  if [ "$full" = 1 ]; then spec
  else
    echo "Spec index (sh $wd/next --full prints it all):"
    for s in $specs; do
      awk "$slug"'
        function out() { if (h != "") printf "%s#%s: %s (%d lines)\n", FILENAME, slug(h), h, NR - at }
        /^## / { out(); h = substr($0, 4); at = NR; next }
        END { if (h == "") printf "%s (%d lines)\n", FILENAME, NR; else { NR++; out() } }' "$s"
    done
    echo
  fi
fi
if [ -n "${OW_ACCEPT:-}" ]; then echo "$OW_ACCEPT"; echo; fi

next= open= yours=
nl='
'
# The work this session holds comes first (war passes OW_MINE), then the
# oldest item that is not taken, waiting on another item, or claimed done.
for m in $mine; do
  next=$(printf '%s\n' "$all" | awk -v FS="$us" -v id="$m" '$2 == id { print $1; exit }')
  if [ -n "$next" ]; then yours=1; break; fi
done
while IFS=$us read -r f id title kind after claimed; do
  [ -n "$f" ] || continue
  [ "$kind" = objective ] && continue
  [ "$f" = "$next" ] && continue
  note= by=$(holder "$id") on=$(blocker "$after")
  if [ -n "$claimed" ]; then note=" [claimed done: war done $id checks and closes it]"
  elif [ -n "$by" ]; then note=" [taken by $by]"
  elif [ -n "$on" ]; then note=" [after $on]"
  elif [ -z "$next" ]; then next=$f; continue
  fi
  open="$open$id $title ($f)$note$nl"
done <<EOF
$all
EOF
if [ -n "$open" ]; then printf 'Open:\n%s\n' "$open"; fi

if [ -n "$next" ]; then
  line=$(printf '%s\n' "$all" | awk -v FS="$us" -v f="$next" '$1 == f { print $2 " " $3 }')
  if [ -n "$yours" ]; then echo "Yours: $line ($next)"
  elif [ -n "${OW_VIA_WAR:-}" ]; then echo "Next: $line ($next); take it: war take ${line%% *}"
  else echo "Next: $line ($next)"; fi
  echo; task "$next"
elif [ -z "$all" ]; then
  echo "Next: nothing open. Write one: war new \"<title>\" --done \"<check>\", or a $wd/<slug>.md by hand."
else
  echo "Next: nothing ready (taken, waiting on another item, or claimed done; see Open)."
fi

[ -n "${OW_VIA_WAR:-}" ] && exit 0
echo
echo "This list cannot see who has taken what (war next can). Record progress under the item's ## Progress; without war, finish with a line: - done at <commit>"
command -v war >/dev/null 2>&1 && exit 0
url=https://github.com/OpenHuman-Technologies-LLC/OpenWarrant/releases/download/@TAG@/install.sh
sum=@SHA256@
if [ -t 0 ] && [ -t 1 ]; then
  printf 'war @TAG@ is not installed (optional; these files are all the work needs). Install it now? [y/N] '
  read -r yes || yes=
  case $yes in y | Y | yes) ;; *) exit 0 ;; esac
  [ -n "$sum" ] || { echo "this copy pins no checksum; install by hand: $url" >&2; exit 1; }
  tmp=$(mktemp)
  curl -fsSL "$url" -o "$tmp" || { rm -f "$tmp"; echo "could not download $url" >&2; exit 1; }
  got=$( (sha256sum "$tmp" 2>/dev/null || shasum -a 256 "$tmp") | cut -d' ' -f1)
  [ "$got" = "$sum" ] || { rm -f "$tmp"; echo "install.sh checksum $got, want $sum: not installed" >&2; exit 1; }
  OW_VERSION=@TAG@ bash "$tmp"; rm -f "$tmp"
else
  echo "Optional, to add takes and checks: curl -fsSLo /tmp/war-install.sh $url && echo '$sum  /tmp/war-install.sh' | sha256sum -c - && OW_VERSION=@TAG@ bash /tmp/war-install.sh"
fi
