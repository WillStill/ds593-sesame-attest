from django.shortcuts import redirect, render
from .models import Comment, Post





def index(request):
    post, _ = Post.objects.get_or_create(
        id=1,
        defaults={'title': 'Sample Post TITLE',
                  'content': 'This is text, lovely text body, lalalalala'}
    )
    username = request.session.get('username')
    return render(request,
                'index.html',
                {'post': post,
                'username': username})


def login(request):
    if request.method == 'POST':
        username = request.POST.get('username')
        if username:
            request.session['username'] = username
            return redirect('index')
    return render(request, 'login.html')


def logout(request):
    if 'username' in request.session:
        del request.session['username']
    return redirect('index')


def add_comment(request, post_id):
    username = request.session.get('username')
    post = Post.objects.get(id=post_id)
    if request.method == 'POST' and username:
        content = request.POST.get('content')
        Comment.objects.create(post=post, author=username, content=content)
    return render(request, 'index.html', {'post': post, 'username': username})