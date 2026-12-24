#!/bin/sh
# Checks the specification with TLC and then compares the Rust code with it.
# It needs Java, and downloads TLC the first time.
set -eu
cd "$(dirname "$0")/.."

# The files of v1.8.0 are built again with every change of TLC, so their checksum does not last
version=v1.7.4
checksum=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
output=$PWD/target/spec
tlc=$output/tla2tools-$version.jar

mkdir -p "$output"
if [ ! -f "$tlc" ]; then
    curl --fail --silent --show-error --location --output "$tlc.download" \
        "https://github.com/tlaplus/tlaplus/releases/download/$version/tla2tools.jar"
    echo "$checksum  $tlc.download" | sha256sum --check --quiet
    mv "$tlc.download" "$tlc"
fi

run_tlc() {
    java -XX:+UseParallelGC -jar "$tlc" -workers auto -metadir "$output/states" "$@"
}

cd spec
run_tlc -config Tournament.cfg Tournament
for model in ThreePlayers OneRound; do
    run_tlc -config $model.cfg -dump dot,actionlabels "$output/$model" Tournament
done
cd ..

PALLAS_TLA_GRAPHS=$output cargo test --locked --test tournament_specification -- --ignored
