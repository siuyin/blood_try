.PHONY: gen-assets check test web-hello datecalc cal webcal cal-docker clean

# Regenerate committed assets_gen.blood for every app that has an assets/ directory.
gen-assets:
	blood run tools/gen_assets.blood

check: gen-assets
	blood check

test: gen-assets
	blood test

# Build a static musl binary at the repo root.
web-hello: gen-assets
	blood build --release web_hello.main --target x86_64-unknown-linux-musl -o web_hello

datecalc: gen-assets
	blood build --release datecalc.main --target x86_64-unknown-linux-musl -o datecalc

webcal: gen-assets
	blood build --release webcal.main --target x86_64-unknown-linux-musl -o webcal

cal:
	blood build --release cal.main --target x86_64-unknown-linux-musl -o cal

# Build the siuyin/bcal docker image using the static cal binary
cal-docker: cal
	docker build -t siuyin/bcal -f cli/cal/Dockerfile .

# Remove build artifacts (gitignored binaries and caches).
clean:
	rm -rf hello web_hello datecalc cal webcal .blood build bin out dist
