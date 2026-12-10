# Security policy

## Report a vulnerability privately

Use [Report a vulnerability on GitHub](https://github.com/lotsaai/pairidaeza/security/advisories/new). Do not disclose an unpatched vulnerability through a public issue or pull request. Include the affected revision, the component, the access needed, and the impact. Use test accounts and synthetic data. Do not attach live tokens, credentials, or another user's data.

## Security review policy

Use the [threat model](docs/security/threat-model.md) for deployment assumptions and trust boundaries. Base findings on a reachable path and a security consequence. Cite the affected code, the caller's starting permissions, the control that fails, and what becomes accessible or mutable. Mark deployment assumptions that the repository cannot verify. Keep sensitive evidence out of GitHub comments.

- Authenticate every non-public operation at its own ingress. Preserve transaction binding and replay protection in browser and native sign-in. Preserve the browser's origin and cross-site request forgery checks on cookie-authenticated mutations. Do not accept an ID token or a browser session as an API bearer credential.
- Authorise reads and writes for the verified identity and target organisation, space, or user. Apply the same boundary to lists, search and snippets, bulk operations, and indirect references. A resource ID, client-supplied role, or matching network location does not confer access.
- Keep browser provider tokens server-side. Keep model keys write-only at public API boundaries. Keep secrets and private content out of logs, traces, errors, and build artifacts. Preserve authenticated binding of sealed content to its owner, row, and field. Key maintenance must preserve access to data that still depends on old key versions.
- Keep untrusted input from determining where credentials are forwarded or what privileged operation runs. Review destination and redirect handling, parser and query limits, and changes that mix untrusted CI inputs with credentials or write permissions.

Treat broad authentication bypass, broad cross-tenant compromise, or compromise of key material capable of exposing many tenants as Critical when the code and deployment support that impact. Treat unauthorised access to another tenant's private data or another user's credential as High even if one operation is affected. Adjust severity for actual reachability, prerequisites, and impact. Do not dismiss a path because it uses fixtures in development; exclude it only when it cannot affect a deployed service or release artifact.
