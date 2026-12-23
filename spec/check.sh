#!/bin/sh
# Checks the specification with TLC and then compares the Rust code with it.
# It needs Java, and downloads TLC the first time.
set -eu
cd "$(dirname "$0")/.."

version=v1.8.0
checksum=b6cd3c359d6b9f5ee8af6699fb8e0e87606cbbff644954fbe79fd8f4b68da6f7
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
