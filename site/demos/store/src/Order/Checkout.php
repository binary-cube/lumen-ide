<?php

namespace App\Order;

use App\Cart\Cart;
use App\Pricing\PriceCalculator;
use Psr\Log\LoggerInterface;

/**
 * Turns a cart into an order.
 */
class Checkout
{
    public function __construct(
        private readonly PriceCalculator $prices,
        private readonly LoggerInterface $logger,
    ) {
    }

    public function place(Cart $cart, string $customer): Order
    {
        if ($cart->isEmpty()) {
            throw new \InvalidArgumentException('The cart is empty.');
        }

        $order = new Order($customer, $cart->items(), $this->prices->total($cart));
        $order->markAs(OrderStatus::Paid);

        $this->logger->info('Order placed', [
            'items' => $cart->count(),
            'total' => $order->total->format(),
        ]);

        return $order;
    }
}
