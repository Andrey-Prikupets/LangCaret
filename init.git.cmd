set REPO_NAME=%1
set TOKEN=%2

set LOGIN_NAME=prikupets%%40narod.ru
set USERNAME=Andrey-Prikupets

if not exist ".git" (
    git init
)

git remote add origin https://github.com/%USERNAME%/%REPO_NAME%.git
git config --local --unset-all credential.helper
git config --local credential.helper ""
git config --local credential.helper "store --file=.git/credentials"
git config --local credential.useHttpPath true
git config --local credential.helper ""
git config --local --add credential.helper "store --file=.git/credentials"
powershell -Command "[IO.File]::WriteAllText('.git/credentials', 'https://' + $env:LOGIN_NAME + ':' + $env:TOKEN + '@github.com/' + $env:USERNAME + '/' + $env:REPO_NAME + '.git' + [char]10)"

git add .
git commit -m "Initial commit"
git branch -M main
git push -u origin main
