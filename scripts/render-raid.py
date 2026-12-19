"""Render the original building previews. Python 3, numpy, Pillow.
No game textures, models or screenshots are used. Coordinates are in metres.
"""
from pathlib import Path
import math
import random

import numpy as np
from PIL import Image

SIZE = 384
SUN = np.array([-.65, .85, .58])
SUN /= np.linalg.norm(SUN)
OUT = Path(__file__).resolve().parents[1] / 'resources' / 'raid'
COLORS = [(147, 104, 67), (155, 151, 139), (145, 85, 51), (89, 106, 113)]


def preview(part, grade):
    rng = random.Random(100 * part + grade)
    noise = np.random.default_rng(77 + part)
    frame = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    depth = np.full((SIZE, SIZE), -100.)
    planar = 3 <= part <= 8
    yaw, pitch = (.58, .62) if planar else (.51, .30)
    c, s = math.cos(yaw), math.sin(yaw)
    a, b = math.cos(pitch), math.sin(pitch)
    mat = np.array([[c, 0, s], [-b*s, -a, b*c], [-a*s, b, a*c]])
    scale = SIZE * (.214 if planar else .245)

    def face(p, u, v, col, kind, tile=None):
        normal = np.cross(u, v)
        normal /= np.linalg.norm(normal)
        if normal @ mat[2] < 0:
            normal *= -1
        origin = mat @ p * scale + np.array([SIZE/2, SIZE/2, 0])
        basis = mat @ np.array([u, v]).T * scale
        xy = np.array([origin, origin + basis[:,0], origin + basis[:,1],
                       origin + basis.sum(axis=1)])[:, :2]
        x, y = np.maximum(0, xy.min(axis=0).astype(int))
        r, h = np.minimum(SIZE, xy.max(axis=0).astype(int)+1)
        if r <= x or h <= y or abs(np.linalg.det(basis[:2])) < .01:
            return
        j, i = np.mgrid[y:h, x:r]
        U, V = np.linalg.inv(basis[:2]) @ np.stack([(i-origin[0]).ravel(), (j-origin[1]).ravel()])
        U, V = U.reshape(i.shape), V.reshape(j.shape)
        z = origin[2] + U*basis[2,0] + V*basis[2,1]
        mask = (U >= 0) & (V >= 0) & (U <= 1) & (V <= 1) & (z > depth[y:h,x:r])
        if tile is not None:
            i0, j0, nx, ny = tile
            mask &= (i0 + U) / nx + (j0 + V) / ny <= 1
        uu, vv = U[mask], V[mask]
        grain = noise.normal(0, .057, uu.shape)
        edge = np.minimum(np.minimum(uu,1-uu)*np.linalg.norm(u),
                          np.minimum(vv,1-vv)*np.linalg.norm(v))
        if kind == 0:
            grain += .09*np.sin(71*uu + 2*np.sin(vv*7)) + .07*np.sin(191*uu+vv*6)
        elif kind == 1:
            grain += .08*np.sin(uu*13+2*np.sin(vv*11)) + .05*np.cos(vv*38+uu*7)
        elif kind == 2:
            grain += .17*np.sin(uu*math.pi*19) + .08*np.sin(vv*6+uu*5)
        elif kind == 3:
            grain += .045*np.cos(uu*12-vv*6)
            grain += .3*((np.minimum(uu,1-uu)-.085)**2+(np.minimum(vv,1-vv)-.085)**2 < .0008)
        shade = np.clip(.54+.60*max(0, normal @ SUN) + grain, .23, 1.5)
        shade *= np.where(edge < .009,.58,np.where(edge < .02,1.15,1))
        frame[y:h,x:r,:3][mask] = np.clip(shade[:,None] * col,0,255)
        frame[y:h,x:r,3][mask] = 255
        depth[y:h,x:r][mask] = z[mask]

    def box(x,y,z,w,h,d,kind=-1):
        p = np.array([x,y,z])
        u,v,t = np.diag([w,h,d])
        col = np.array(COLORS[kind] if kind>=0 else (78,68,57)) * rng.uniform(.78,1.2)
        face(p+t,u,v,col,kind)
        face(p+v,u,t,col,kind)
        face(p,t,v,col,kind)

    if planar:
        tri = part in (4,6,8)
        roof = part in (5,6)
        thick = .76 if part in (7,8) else .23
        drop = 1.65 if roof else 0
        base = np.array([-1.45, thick/2+drop/2,-1.45])
        U,V = np.array([2.9,0,0]),np.array([0,-drop,2.9])
        down = np.array([0,-thick,0])
        if tri:
            # Equilateral footprint. Clip each surface tile in model space
            # before the depth test, keeping the visible vertical edges.
            base[2] = -1.26
            V = np.array([1.45,-drop,2.52])
            face(base+U,V-U,down,np.array(COLORS[grade])*.82,grade)
        else:
            face(base+V,U,down,COLORS[grade],grade)
        face(base,V,down,np.array(COLORS[grade])*.7,grade)
        nx,ny = [(11,1),(6,7),(4,2),(3,3)][grade]
        for j in range(ny):
            for i in range(nx):
                face(base+U*i/nx+V*j/ny,U/nx,V/ny,
                     np.array(COLORS[grade])*rng.uniform(.74,1.18),grade,
                     (i,j,nx,ny) if tri else None)
    else:
        height = {1:1.55,2:.83}.get(part,3.)
        nx,ny = [(14,1),(6,9),(5,3),(4,3)][grade]
        if part>=9:
            nx,ny=8,8
        ny=max(1,round(ny*height/3))
        for j in range(ny):
            for i in range(nx):
                if part==9 and 2<=i<6 and j<6: continue
                if part==10 and 1<=i<7 and 3<=j<7: continue
                if part==11 and 1<=i<7 and j<7: continue
                x=-1.52+3.04*i/nx
                y=-height/2+height*j/ny
                box(x,y,-.15,3.04/nx,height/ny,.26+rng.random()*(.10 if grade==1 else .018),grade)
        if grade!=1:
            for x in [-1.52,1.40]:
                box(x,-height/2,-.18,.12,height,.4)
            for y in [height/2-.09,-height/2]:
                if y<0 and part in (9,11): continue
                box(-1.54,y,.15,3.08,.085,.075)
            if part<9 and grade in (0,2):
                box(-1.5,-.05,.15,3,.1,.06)
                face(np.array([-1.38,-height*.42,.23]),np.array([2.76,height*.8,0]),
                     np.array([0,.13,0]),(100,77,55),0)
    return Image.fromarray(frame).resize((112,112),Image.Resampling.LANCZOS)


if __name__ == '__main__':
    OUT.mkdir(exist_ok=True)
    atlas = Image.new('RGBA',(112*4,112*12))
    for part in range(12):
        for grade in range(4):
            atlas.paste(preview(part,grade),(grade*112,part*112))
    atlas.save(OUT/'buildings.png',optimize=True)
