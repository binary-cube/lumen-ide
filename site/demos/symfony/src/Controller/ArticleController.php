<?php

namespace App\Controller;

use App\Service\ArticleFinder;
use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\Routing\Attribute\Route;

final class ArticleController extends AbstractController
{
    public function __construct(private readonly ArticleFinder $articles)
    {
    }

    #[Route('/', name: 'article_list')]
    public function list(): Response
    {
        return $this->render('article/list.html.twig', [
            'articles' => $this->articles->latest(),
        ]);
    }

    #[Route('/articles/{slug}', name: 'article_show')]
    public function show(string $slug): Response
    {
        return $this->render('article/show.html.twig', [
            'article' => $this->articles->bySlug($slug),
        ]);
    }

    #[Route('/articles/{slug}/publish', name: 'article_publish', methods: ['POST'])]
    public function publish(string $slug): Response
    {
        $this->articles->publish($slug);

        return $this->redirectToRoute('article_show', ['slug' => $slug]);
    }
}
