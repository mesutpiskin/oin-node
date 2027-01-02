# OIN pilot gateway

A separate, optional Python 3.9+ process can share several OIN Nodes with local server applications. It registers active model sessions, issues per-client keys, routes by model and availability, and tracks volunteer work or simulated credit transfers. The desktop client works independently.

The gateway listens on **127.0.0.1 only**. Keep it local. There is no public listener, hosted operator, bank integration or real payout. A request goes to one model on one provider. Any provider selected for that model can read the prompt. Register only trusted providers and obtain their permission first.

## Start with one Mac

Run the following from the repository root in a private terminal. First load a model in OIN Node and start sharing at `http://127.0.0.1:8443`. Use a different port for the gateway. This example uses a temporary private directory and an in-memory ledger.

```sh
work=$(mktemp -d)
export OIN_ADMIN_TOKEN=$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')
python3 -B gateway/server.py --port 8787 &
gateway_pid=$!
```

Wait for the startup line containing port 8787. Then register the provider and provision a client. Paste the **node session token** at the hidden prompt. The administrator secret is a different credential.

```sh
python3 -B gateway/manage.py --port 8787 register mac
python3 -B gateway/manage.py --port 8787 issue study --quota 20 --key-file "$work/study.key"
python3 -B gateway/manage.py --port 8787 stats
```

Save the returned client ID for rotation and revocation. The client only needs the new key. In a separate application environment keep the client key private and exclude provider and administrator secrets. This subshell exercises the same boundary.

```sh
(
  unset OIN_ADMIN_TOKEN OIN_API_TOKEN OIN_SANDBOX_SECRET
  export OIN_CLIENT_KEY=$(cat "$work/study.key")
  python3 -B gateway/manage.py --port 8787 models
  python3 -B - <<'PY'
import http.client, json, os

def request(path, body=None):
    conn = http.client.HTTPConnection("127.0.0.1", 8787, timeout=185)
    headers = {"Authorization": "Bearer " + os.environ["OIN_CLIENT_KEY"],
               "Content-Type": "application/json"}
    try:
        conn.request("POST" if body else "GET", path, json.dumps(body) if body else None, headers)
        with conn.getresponse() as response:
            if response.status != 200:
                raise RuntimeError(response.status)
            return json.load(response)
    finally:
        conn.close()

model = request("/v1/models")["data"][0]["id"]
result = request("/v1/chat/completions", {
    "model": model, "messages": [{"role": "user", "content": "What is a token?"}],
    "max_tokens": 32
})
print(result["choices"][0]["message"]["content"])
PY
  python3 -B gateway/manage.py --port 8787 usage
)
```

For a second authorized provider, pass `register lab --endpoint https://192.168.1.20:8443 --certificate /path/to/session.pem` with the actual private address and the PEM transferred over a trusted channel. Use the currently active token. The gateway checks the IP and trusts the supplied certificate only. Plain HTTP is limited to 127.0.0.1. The admin can also supply the token through `OIN_API_TOKEN`. Unset that variable before registering a different node.

### Key and provider lifecycle

Use the client ID returned when issuing the key. A quota is the lifetime limit of successful requests. Rotation changes the secret while retaining the balance, quota and usage. Revocation permanently blocks new calls. Requests already admitted can finish. A file destination must be new. Without `--key-file`, secrets are shown only on a terminal.

```sh
python3 -B gateway/manage.py --port 8787 quota "$client_id" --quota 40
python3 -B gateway/manage.py --port 8787 rotate "$client_id" --key-file "$work/new.key"
python3 -B gateway/manage.py --port 8787 revoke "$client_id"
python3 -B gateway/manage.py --port 8787 remove mac
```

Registration probes the provider's authenticated model list. Each endpoint and name must be unique. Remove the old registration and register again after a provider changes its model, session token or certificate. A busy provider must finish before removal. To immediately revoke access on the Mac, **Stop sharing** inside OIN Node. End the example with `kill "$gateway_pid"` and `unset OIN_ADMIN_TOKEN`. Delete unused key files securely.

## Routing and accounting

- **Admission** checks the client quota and reserves the maximum cost of the selected provider for the duration of the request. Busy nodes each have one slot. This gateway does not forward queue headers. Use direct sharing for OIN's optional waiting queue.
- **Selection** first matches the exact model identifier, then chooses the lowest eligible price and the least recently selected idle provider at that price. Free volunteer nodes are preferred. Only clients that explicitly set `X-OIN-Max-Credits` above zero can spend test credits. Each price is an integer charge per completed request.
- **Recovery** tries up to four nodes on connection establishment failures or explicit pre-generation refusals (401, 404 or 429). A refused or unreachable node briefly cools down. Model discovery reports registered sessions outside cooldown, so a stopped provider may still be listed until tried. Timeouts, partial streams and ambiguous upstream failures are never replayed on another node.
- **Settlement** counts only a completed generation. Client disconnects detected while waiting interrupt the upstream connection. A completion that raced a disconnect may already have been recorded. Stream completion requires the terminal marker. Chat SSE lacks native token totals, so its successful requests increment `unmetered_streams` and contribute no guessed token counts. JSON and Messages SSE report actual counts.
- **Storage** defaults to volatile state. For restart persistence, supply `--db "$work/ledger.sqlite3"` with a private path outside the repository. One gateway owns a database at a time. SQLite contains credential hashes, client metadata, aggregate usage, completed request identifiers, timestamps, provider names, model IDs, counts and invoice events. Provider addresses, raw credentials and prompts never enter the ledger. Re-register nodes after each restart. Keep the ledger private. A revoked key cannot spend any remaining credits.

## Sandbox payments

Opt in **before** starting the gateway by setting an independent high-entropy `OIN_SANDBOX_SECRET` in the operator environment. Use it only with the gateway and the local payment simulator. A test invoice is bound to the authenticated client's ID and an integer credit amount. The client can create invoices but cannot authorize their settlement.

```sh
# Operator setup before launching the server
export OIN_SANDBOX_SECRET=$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')
# After launch, register a new provider at two test credits per completed request.
python3 -B gateway/manage.py --port 8787 register test-mac --price 2
# Client terminal with OIN_CLIENT_KEY set, without the sandbox secret
python3 -B gateway/manage.py --port 8787 invoice 10
# In the operator terminal replace the invoice ID with the returned ID.
python3 -B gateway/sandbox.py --port 8787 --invoice INVOICE_ID --credits 10
```

The simulator signs the exact JSON bytes with HMAC-SHA256 and sends a hex signature in `X-OIN-Signature` to `POST /sandbox/settle`. A valid event must carry a unique event ID, an existing unpaid invoice ID, the exact credit amount, mode `sandbox` and state `paid`. Retrying the same invoice and event with `--event EVENT_ID` credits zero additional units. Reusing an event for a different invoice or submitting a second payment produces HTTP 409. An unset simulator secret disables invoicing and settlement. There are no payment cards, cash transfers or third-party webhooks.

For the sample request add `headers["X-OIN-Max-Credits"] = "2"` in the client. After a successful two-credit generation, client usage shows eight remaining units and admin stats show two earned by the provider. This ledger is a local test model. It does not establish the trust, audits, disputes or settlement guarantees required for paid public use.

## HTTP reference

Send one `Authorization: Bearer` credential to the gateway. Admin and client credentials have disjoint scopes. The gateway supplies provider credentials itself. Use JSON bodies of at most 128 KiB, with no browser Origin header. At most 32 active connections are accepted. Upstream responses are limited to 4 MiB per request. Streaming uses server-sent events. A stream ending without its completion marker is incomplete.

| Method and route | Credential | Body or result |
|---|---|---|
| POST /admin/nodes | Admin | `name`, `endpoint`, `token`, optional `certificate` PEM and `price` |
| POST /admin/remove | Admin | `name` |
| POST /admin/keys | Admin | `name`, `quota` → `id`, `key` |
| POST /admin/rotate or /admin/revoke | Admin | `id` |
| POST /admin/quota | Admin | `id`, `quota` |
| GET /admin/stats | Admin | Registry, client usage and provider balances |
| GET /v1/models | Client | Registered model IDs |
| POST /v1/chat/completions | Client | OIN chat JSON or SSE |
| POST /v1/messages | Client | OIN Messages JSON or SSE with `anthropic-version: 2023-06-01` |
| GET /v1/usage | Client | Quota, successful requests, tokens, balances and in-flight reservations |
| POST /v1/invoices | Client | `credits` → sandbox invoice |
| POST /sandbox/settle | Simulator signature | One signed test event |

Use HTTP status 401 to detect a bad credential, 402 for insufficient sandbox budget, 404 for an unknown model, 409 for conflicts, 429 for a quota or capacity limit, and 502 or 503 for a provider issue. Check `error.code` before deciding whether to retry.

## Verify locally

```sh
python3 -B -m unittest discover -s gateway -p 'test_*.py'
# After following the real model prerequisites in CONTRIBUTING.md
OIN_DEVICE=Metal python3 -B qa/check_gateway.py --driver native/target/debug/examples/pilot --providers 2
```

The two-provider test runs separate processes on one machine and loads two copies of the model. It requires enough memory for both. It cannot establish private network acceptance on a second device.
