<?php

namespace App\Catalog;

use App\Money;
use PDO;

/**
 * The products, read from the database.
 */
class ProductRepository
{
    public function __construct(private readonly PDO $database)
    {
    }

    public function find(string $sku): ?Product
    {
        $query = $this->database->prepare('SELECT * FROM products WHERE sku = ?');
        $query->execute([$sku]);
        $row = $query->fetch(PDO::FETCH_ASSOC);

        return $row ? $this->product($row) : null;
    }

    /**
     * @return list<Product>
     */
    public function bestSellers(int $limit = 10): array
    {
        $query = $this->database->prepare(<<<SQL
            SELECT p.*, SUM(i.quantity) AS sold
            FROM products p
            JOIN order_items i ON i.product_id = p.id
            GROUP BY p.id
            ORDER BY sold DESC
            LIMIT ?
            SQL);
        $query->execute([$limit]);

        return array_map($this->product(...), $query->fetchAll(PDO::FETCH_ASSOC));
    }

    /**
     * @param array<string, mixed> $row
     */
    private function product(array $row): Product
    {
        return new Product($row['sku'], $row['title'], new Money($row['price']), $row['stock']);
    }
}
