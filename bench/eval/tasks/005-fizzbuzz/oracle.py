import sys
n=int(open(sys.argv[1]).read())
for i in range(1,n+1): print("FizzBuzz" if i%15==0 else "Fizz" if i%3==0 else "Buzz" if i%5==0 else i)
