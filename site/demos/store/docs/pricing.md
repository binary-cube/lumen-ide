# How prices are worked out

The calculator goes through the discounts and keeps **the best one**: they never add up.

1. The cart's subtotal, in cents
2. The best discount taken off
3. Shipping, free from 50 €

| Discount | Applies to | Takes off |
|----------|------------|----------:|
| `PercentOff` | a cart above an amount | 10 % |
| `ThirdOneFree` | three of the same product | one of them |
