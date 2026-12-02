#!/usr/bin/env sh
# Prints the docs directory of the laravel-rust version Cargo.lock pins. Unlike the skeleton's
# version, it needs no Python, whose Windows `python3` is often only a Store stub.
set -eu

version=$(cargo pkgid -p laravel-rust | sed 's/.*@//')

for docs in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/laravel-rust-"$version"/docs; do
    if [ -d "$docs" ]; then
        echo "$docs"
        exit 0
    fi
done

echo "laravel-rust $version isn't downloaded yet; run \`cargo fetch\`" >&2
exit 1
