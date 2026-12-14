# Pixel Store

A small online store: a **catalog**, a **cart**, discounts and a checkout, in PHP and
TypeScript.

## Getting started

1. Copy `.env.example` to `.env` and fill in the database
2. Start the services with `docker compose up`
3. Open <http://localhost:8080>

```php
$cart = new Cart();
$cart->add($products->find('KB-01'), quantity: 2);

echo $calculator->total($cart)->format();
```

## How an order goes through

```mermaid
flowchart LR
    A[Cart] --> B{In stock?}
    B -- yes --> C[Payment]
    B -- no --> D[Ask for another]
    C --> E[Order shipped]
```

## What's inside

| Folder | Holds | Written in |
|--------|-------|:----------:|
| `src/` | Catalog, cart, pricing, orders | PHP |
| `assets/` | The storefront | TypeScript |
| `database/` | The schema and the reports | SQL |
| `http/` | Requests to try the API with | HTTP |

> Prices are kept in cents: no rounding until they are shown.

- [x] Cart and discounts
- [x] Checkout
- [ ] Gift cards
