-- The customers who spent the most in the last 90 days.
WITH recent AS (
    SELECT customer_id, COUNT(*) AS orders, SUM(total) AS spent
    FROM orders
    WHERE status IN ('paid', 'shipped')
      AND placed_at >= NOW() - INTERVAL 90 DAY
    GROUP BY customer_id
)
SELECT c.name, c.country, r.orders,
       ROUND(r.spent / 100, 2) AS spent,
       CASE WHEN r.spent > 100000 THEN 'gold' ELSE 'regular' END AS tier
FROM customers c
JOIN recent r ON r.customer_id = c.id
ORDER BY r.spent DESC
LIMIT 20;
