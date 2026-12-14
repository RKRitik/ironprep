# Minimum Coins (Greedy, Canonical Denominations)

Given an amount to make and an unlimited supply of coin denominations (a *canonical* coin system, like US currency: `1, 5, 10, 25`), use the greedy strategy — repeatedly take the largest denomination that fits — and return the minimum number of coins.

Denominations may arrive in **any order**; sort them descending first. A `1` coin is always present. Return `0` for amount `0`.
