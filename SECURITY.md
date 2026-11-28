# security policy

report vulnerabilities to the maintainer privately rather than opening a
public issue. include affected versions, reproduction steps and impact.

pixl treats image input as untrusted. dimension, pixel-count and buffer
limits are enforced before allocation. malformed decoder input returns an
error. report any path that panics or allocates without a limit.

supported versions: latest 0.1.x release.
