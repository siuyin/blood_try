# Build the static `cal` binary on the host with `make cal` (musl target), then
# run it in a distroless static image.
FROM gcr.io/distroless/static-debian13:nonroot

COPY cal /cal

USER nonroot

ENTRYPOINT ["/cal"]
