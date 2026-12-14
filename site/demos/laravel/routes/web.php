<?php

use App\Http\Controllers\BookController;
use App\Http\Controllers\ReviewController;
use Illuminate\Support\Facades\Route;

Route::get('/', [BookController::class, 'index'])->name('books.index');
Route::get('/books/{book}', [BookController::class, 'show'])->name('books.show');
Route::post('/books/{book}/borrow', [BookController::class, 'borrow'])->name('books.borrow');
Route::get('/books/{book}/reviews', [ReviewController::class, 'index'])->name('reviews.index');
Route::post('/books/{book}/reviews', [ReviewController::class, 'store'])->name('reviews.store');
