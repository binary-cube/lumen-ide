@extends('layouts.app')

@section('title', 'Books')

@section('content')
    <h1>Books to borrow</h1>

    @forelse ($books as $book)
        <article class="book">
            <h2>
                <a href="{{ route('books.show', $book) }}">{{ $book->title }}</a>
            </h2>
            <p>{{ $book->author }} · {{ $book->pages }} pages</p>

            @if ($book->borrowed_by)
                <span class="badge">Borrowed</span>
            @else
                <form method="post" action="{{ route('books.borrow', $book) }}">
                    @csrf
                    <button type="submit">Borrow</button>
                </form>
            @endif
        </article>
    @empty
        <p>No books yet.</p>
    @endforelse

    {{ $books->links() }}
@endsection
