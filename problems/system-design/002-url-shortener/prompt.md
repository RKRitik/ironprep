# URL Shortener (TinyURL)

Design a highly available URL shortening service supporting:

- `POST /api/v1/shorten` -> returns a 7-character short URL
- `GET /{code}` -> `301` or `302` redirect to the original URL in `< 20ms` p99

## Scale Targets

- **Writes:** ~40 URLs/sec (100M/month)
- **Reads:** ~4,000 redirects/sec (100:1 read-heavy)
- **Retention:** 5+ years

## Interview deliverables

Sketch the read and write paths and explain the choices behind them:

1. Generate a collision-free 7-character code without putting a global lock on
   the request path.
2. Keep `GET /{code}` below 20 ms p99 during cache loss and a hot-key spike.
3. Define the storage key, TTL/eviction policy, redirect semantics, and a safe
   migration path when the code space grows.

## Reference solution

Use stateless API servers behind a load balancer. Allocate disjoint numeric ID
ranges to workers, Base62-encode the IDs, and write `{code, long_url,
created_at, owner, expires_at}` to a replicated key-value store partitioned by
`code`. The redirect path checks an LRU/Redis cache first and falls back to the
store on a miss, populating the cache with a bounded TTL. A CDN can absorb
popular redirects. Return `302` when destinations may change; use `301` only
when the mapping is immutable. Rate-limit creation, validate schemes, and keep
analytics asynchronous through a queue so tracking never blocks redirects.
