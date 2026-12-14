<?php

namespace App\Http\Controllers;

use App\Models\Book;
use Illuminate\View\View;

class ReviewController extends Controller
{
    public function index(Book $book): View
    {
        return view('books.reviews', ['reviews' => $book->reviews]);
    }
}
