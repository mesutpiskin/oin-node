# Security

If GitHub offers **Report a vulnerability** on the [Security tab](https://github.com/mesutpiskin/oin-node/security), use it to send a private report. Otherwise, request a private contact channel in an issue without disclosing the vulnerability. Include the affected revision, platform and minimal reproduction in the private report only.

Never attach session tokens, private keys, private prompts or model files. Stop sharing immediately if a token is exposed. Starting a new session rotates the credentials.

Use trusted GGUF files. The [inference helper](engine/README.md) runs in a separate process without a filesystem or network sandbox. Keep HTTP on loopback and verify the session certificate for private network access.
