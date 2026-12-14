<?php

namespace App\Http\Controllers;

use App\Models\Book;
use Illuminate\Http\RedirectResponse;
use Illuminate\View\View;

class BookController extends Controller
{
    public function index(): View
    {
        return view('books.index', [
            'books' => Book::query()->latest()->paginate(config('books.per_page')),
        ]);
    }

    public function show(Book $book): View
    {
        return view('books.show', ['book' => $book]);
    }

    public function borrow(Book $book): RedirectResponse
    {
        $book->borrow(auth()->user());

        return redirect()->route('books.show', $book);
    }
}
