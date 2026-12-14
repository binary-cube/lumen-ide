<?php

namespace App;

/**
 * An amount in cents, with its currency: never a float.
 */
final readonly class Money
{
    public function __construct(
        public int $cents,
        public string $currency = 'EUR',
    ) {
    }

    public function plus(Money $other): self
    {
        return new self($this->cents + $other->cents, $this->currency);
    }

    public function minus(Money $other): self
    {
        return new self(max(0, $this->cents - $other->cents), $this->currency);
    }

    public function times(int $quantity): self
    {
        return new self($this->cents * $quantity, $this->currency);
    }

    public function percent(int $percent): self
    {
        return new self(intdiv($this->cents * $percent, 100), $this->currency);
    }

    public function format(): string
    {
        return number_format($this->cents / 100, 2) . ' ' . $this->currency;
    }
}
