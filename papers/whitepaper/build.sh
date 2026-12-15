#!/bin/sh
# Builds the white paper from one text.
#   build.sh preprint   white, coloured, pdfLaTeX      -> build/preprint/whitepaper.pdf
#   build.sh dark       dark, XeLaTeX (the site's look) -> build/dark/whitepaper.pdf
#   build.sh arxiv      a tarball of exactly what arXiv needs, compiled once in a clean directory
#                       with nothing but pdflatex to prove it                      -> dist/emrac-whitepaper-arxiv.tar.gz
# Needs a TeX Live with the packages the style names; the dark build also needs the Inter font.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
mode=${1:-preprint}

stage() {   # copy the sources into $1, following links, without build products or the evaluation's data
    mkdir -p "$1"
    cp -L whitepaper.tex emrac-style.sty references.tex ch*.tex "$1/"
    mkdir -p "$1/figs" "$1/eval/results/final"
    cp -L figs/* "$1/figs/"
    cp -L eval/results/final/table-*.tex "$1/eval/results/final/"
}
run() {     # engine, directory: two passes, then the log is checked for what must not be there
    ( cd "$2" && "$1" -interaction=nonstopmode -halt-on-error whitepaper.tex >/dev/null && "$1" -interaction=nonstopmode -halt-on-error whitepaper.tex >/dev/null )
    if grep -q "Citation.*undefined\|Reference.*undefined" "$2/whitepaper.log"; then echo "undefined references:"; grep "undefined" "$2/whitepaper.log" | head; exit 1; fi
    echo "built $2/whitepaper.pdf ($(pdfinfo "$2/whitepaper.pdf" | awk '/^Pages/{print $2}') pages, $(grep -c 'Overfull \\hbox' "$2/whitepaper.log") overfull boxes)"
}

case $mode in
preprint) rm -rf build/preprint; stage build/preprint; run pdflatex build/preprint ;;
dark)     rm -rf build/dark; stage build/dark; run xelatex build/dark ;;
arxiv)
    rm -rf build/arxiv dist/arxiv-check; stage build/arxiv
    ( cd build/arxiv && rm -f ./*.aux ./*.log )
    mkdir -p dist
    tar -C build -czf dist/emrac-whitepaper-arxiv.tar.gz arxiv
    mkdir -p dist/arxiv-check && tar -C dist/arxiv-check -xzf dist/emrac-whitepaper-arxiv.tar.gz
    run pdflatex dist/arxiv-check/arxiv
    echo "bundle: dist/emrac-whitepaper-arxiv.tar.gz ($(tar -tzf dist/emrac-whitepaper-arxiv.tar.gz | wc -l) entries)"
    ;;
*) echo "usage: build.sh preprint|dark|arxiv" >&2; exit 2 ;;
esac
