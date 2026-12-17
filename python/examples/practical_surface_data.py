"""Original shared fixtures for OpenKernel and independent OCCT constructions."""
import math


def hood_sections():
    return [[(-30, 80*v, 20*v*(1-v)), (0, 80*v, 12+20*v*(1-v)),
             (30, 80*v, 20*v*(1-v))] for v in (0, .5, 1)]


def hood_guides():
    return [[(-30+60*u, 0, 0), (-30+60*u, 80/3, 20/3+20*(1+u)/6),
             (-30+60*u, 160/3, 20/3-20*(1+u)/6), (-30+60*u, 80, 0)] for u in (0, 1)]


def support_points(scale=40):
    square = (0, 0, 1)
    bubble = (0, .5, 0)
    return [[(scale*i/2, scale*j/2,
              scale*(.2*square[i]+.3*square[j]+.1*bubble[i]*bubble[j]))
             for j in range(3)] for i in range(3)]


NEIGHBORS = [((.25,.75),(0,.25)), ((.75,1),(.25,.75)),
             ((.25,.75),(.75,1)), ((0,.25),(.25,.75))]
HOLE_MIDDLES = [(.5,.25),(.75,.5),(.5,.75),(.25,.5)]
SWEEP_PROFILE = [(-10,0,0),(0,6,0),(10,0,0)]
SWEEP_PATH = [(0,0,0),(0,0,120)]


def sweep_point(u, v):
    x = -10+20*u
    y = 12*u*(1-u)
    angle = math.pi*v/2
    scale = 1-.4*v
    return (scale*(x*math.cos(angle)-y*math.sin(angle)),
            scale*(x*math.sin(angle)+y*math.cos(angle)), 120*v)
