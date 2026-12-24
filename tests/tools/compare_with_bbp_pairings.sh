#!/bin/sh
# Generates random tournaments with bbpPairings and checks that Pallas pairs every round the
# same, and that it reads and writes the files without losing anything. It downloads the program for Linux the first time.
#
# Usage: tests/tools/compare_with_bbp_pairings.sh [number of tournaments] [first seed]
set -eu
cd "$(dirname "$0")/../.."

count=${1:-1000}
first_seed=${2:-1}
version=v6.0.0
checksum=bffd2d5a4dc9d86eb3d9886339e8ca446d88683f77559f0889ea0d2040e7d827
output=$PWD/target/bbp
program=$output/bbpPairings-$version/bbpPairings.exe

mkdir -p "$output"
if [ ! -f "$program" ]; then
    archive=$output/bbpPairings.tar.gz
    curl --fail --silent --show-error --location --output "$archive" \
        "https://github.com/BieremaBoyzProgramming/bbpPairings/releases/download/$version/bbpPairings-$version-x86_64-pc-linux.tar.gz"
    echo "$checksum  $archive" | sha256sum --check --quiet
    tar -xzf "$archive" -C "$output"
fi

tournaments=$output/tournaments
rm -rf "$tournaments"
mkdir "$tournaments"

# The seed decides the size of each tournament too, so the same seeds give the same files
awk -v count="$count" -v first="$first_seed" -v directory="$tournaments" '
    function between(low, high) { return low + int(rand() * (high - low + 1)) }
    BEGIN {
        for (seed = first; seed < first + count; seed++) {
            srand(seed)
            players = between(6, 80)
            rounds = between(3, 11)
            if (rounds > players / 2) rounds = int(players / 2)
            file = directory "/" seed ".cfg"
            print "PlayersNumber=" players > file
            print "RoundsNumber=" rounds > file
            print "DrawPercentage=" between(0, 60) > file
            print "ForfeitRate=" between(8, 48) > file
            print "RetiredRate=" between(30, 230) > file
            print "HalfPointByeRate=" between(15, 75) > file
            close(file)
            print seed
        }
    }' |
    # Sometimes the generator reaches a round without a legal pairing, and gives up
    xargs -P "$(nproc)" -I SEED sh -c '
        timeout 20 "$0" --dutch -g "$1/SEED.cfg" -o "$1/SEED.tmp" -s SEED > /dev/null 2>&1 &&
            mv "$1/SEED.tmp" "$1/SEED.trf" || true' "$program" "$tournaments"

generated=$(find "$tournaments" -name '*.trf' | wc -l)
echo "$generated of $count tournaments generated"
if [ "$generated" -lt $((count * 9 / 10)) ]; then
    echo "too few tournaments to compare" >&2
    exit 1
fi

PALLAS_TRF_DIR=$tournaments cargo test --locked --release --test dutch_pairings --test trf
