# URL Shortener (TinyURL)

Design a highly available URL shortening service supporting:

- `POST /api/v1/shorten` -> returns a 7-character short URL
- `GET /{code}` -> `301` or `302` redirect to the original URL in `< 20ms` p99

## Scale Targets

- **Writes:** ~40 URLs/sec (100M/month)
- **Reads:** ~4,000 redirects/sec (100:1 read-heavy)
- **Retention:** 5+ years
