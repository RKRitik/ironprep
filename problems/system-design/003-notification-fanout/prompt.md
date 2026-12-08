# Multi-Channel Notification Pipeline

Design a reliable, multi-tenant notification delivery platform supporting **Push (APNs/FCM)**, **SMS**, and **Email** with:

- Priority lanes (OTP/security alerts `< 2s` vs. marketing digests)
- User opt-out & quiet-hours preferences
- At-least-once delivery with deduplication keys to prevent duplicate alerts
- Dead-letter handling and observability for third-party provider outages
