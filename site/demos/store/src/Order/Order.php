<?php

namespace App\Order;

use App\Cart\CartItem;
use App\Money;
use DateTimeImmutable;

/**
 * A cart that was paid for.
 */
final class Order
{
    private OrderStatus $status = OrderStatus::New;

    /**
     * @param list<CartItem> $items
     */
    public function __construct(
        public readonly string $customer,
        public readonly array $items,
        public readonly Money $total,
        public readonly DateTimeImmutable $placedAt = new DateTimeImmutable(),
    ) {
    }

    public function status(): OrderStatus
    {
        return $this->status;
    }

    public function markAs(OrderStatus $status): void
    {
        if ($this->status->isFinal()) {
            throw new \LogicException("A {$this->status->value} order can't change.");
        }
        $this->status = $status;
    }
}
