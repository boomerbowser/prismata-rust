import socket,sys,time,pathlib
s=socket.create_connection(('127.0.0.1',5580)); time.sleep(.3); s.recv(4096)
s.sendall(b'auth '+pathlib.Path.home().joinpath('.emulator_console_auth_token').read_bytes().strip()+b'\n'); time.sleep(.2); s.recv(4096)
def m(x,y,b): s.sendall(f'event mouse {int(x)} {int(y)} 0 {b}\n'.encode())
def swipe(x0,y0,x1,y1,n=8):
    for i in range(n+1): m(x0+(x1-x0)*i/n,y0+(y1-y0)*i/n,1); time.sleep(.012)
    m(x1,y1,0)
def tap(x,y): m(x,y,1); time.sleep(.04); m(x,y,0)
for a in sys.argv[1:]:
    if a=='next': swipe(250,1300,900,1300)
    elif a=='back': swipe(900,1300,250,1300)
    elif a=='open': tap(540,1300); time.sleep(.09); tap(540,1300)
    elif a=='down': swipe(540,1000,540,1600)
    elif a=='up': swipe(540,1600,540,1000)
    else: tap(*map(int,a.split(',')))
    time.sleep(.3)
time.sleep(.3); print(s.recv(4096)[-60:])
