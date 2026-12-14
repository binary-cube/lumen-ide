<?php

namespace App\Service;

final class ArticleFinder
{
    /** @return list<array{slug: string, title: string}> */
    public function latest(): array
    {
        return [];
    }

    /** @return array{slug: string, title: string} */
    public function bySlug(string $slug): array
    {
        return ['slug' => $slug, 'title' => ''];
    }

    public function publish(string $slug): void
    {
    }
}
