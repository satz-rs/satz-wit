# Security

## Report a vulnerability

Keep suspected vulnerabilities out of public issues and pull requests.
On the repository's **Security** tab, choose **Report a vulnerability** if
available. If private reporting is unavailable, use a private contact on
[the maintainer's profile](https://github.com/fulgas) to ask for a secure
channel before sharing sensitive details.

Include the version or full commit, a minimal reproduction, the expected
behavior and the impact. Remove credentials, private paths and personal data.
State whether the problem also occurs on `master` if you can test safely.

## What to include

For a parsing or binding issue, identify the WIT world, host, target and
enabled crate features. Use a small synthetic document or metadata sample.
Report unexpected access by build helpers, invalid ABI data or unsafe
generated code privately.

For a suspected release mismatch, record the tag, source commit, asset name,
expected digest and observed digest. Stop using the suspect download until
its origin is clear.
