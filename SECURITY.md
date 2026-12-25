# Security Policy

## Supported versions

The latest version of `uriel` on crates.io receives security updates.

## Reporting a vulnerability

Do not open a public GitHub issue for a security problem.

Report it through GitHub private vulnerability reporting:

https://github.com/riya-amemiya/uriel/security/advisories/new

If that form is unavailable, email riya-amemiya+github@tokidux.com.

Include a description of the issue, steps to reproduce, affected versions, and
a proof of concept when you have one.

Please wait for a maintainer response before any public disclosure.

## What to report

Report defects in this crate, including panics, time or memory that grows out
of proportion on a crafted URL, a host, a port, or another component that
differs from the URL Standard and so names another destination, two spellings
of a domain that the crate wrongly keeps apart or wrongly treats as one, and
vulnerabilities in dependencies.
