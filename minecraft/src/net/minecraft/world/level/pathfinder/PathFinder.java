package net.minecraft.world.level.pathfinder;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.DoorTile;
import net.minecraft.world.level.tile.Tile;
import util.IntHashMap;
import util.Mth;

public class PathFinder {
    private LevelSource level;
    private BinaryHeap openSet = new BinaryHeap();
    private IntHashMap<Node> nodes = new IntHashMap<>();
    private Node[] neighbors = new Node[32];

    public PathFinder(LevelSource level) {
        this.level = level;
    }

    public Path findPath(Entity from, Entity to, float maxDist) {
        return this.findPath(from, to.x, to.bb.y0, to.z, maxDist);
    }

    public Path findPath(Entity from, int x, int y, int z, float maxDist) {
        return this.findPath(from, x + 0.5F, y + 0.5F, z + 0.5F, maxDist);
    }

    private Path findPath(Entity e, double xt, double yt, double zt, float maxDist) {
        this.openSet.clear();
        this.nodes.clear();
        Node from = this.getNode(Mth.floor(e.bb.x0), Mth.floor(e.bb.y0), Mth.floor(e.bb.z0));
        Node fstNode = this.getNode(Mth.floor(xt - e.bbWidth / 2.0F), Mth.floor(yt), Mth.floor(zt - e.bbWidth / 2.0F));
        Node to = new Node(Mth.floor(e.bbWidth + 1.0F), Mth.floor(e.bbHeight + 1.0F), Mth.floor(e.bbWidth + 1.0F));
        return this.findPath(e, from, fstNode, to, maxDist);
    }

    private Path findPath(Entity e, Node from, Node to, Node size, float maxDist) {
        from.g = 0.0F;
        from.h = from.distanceTo(to);
        from.f = from.h;
        this.openSet.clear();
        this.openSet.insert(from);
        Node closest = from;

        while (!this.openSet.isEmpty()) {
            Node x = this.openSet.pop();
            if (x.equals(to)) {
                return this.reconstruct_path(from, to);
            }

            if (x.distanceTo(to) < closest.distanceTo(to)) {
                closest = x;
            }

            x.closed = true;
            int neighborCount = this.getNeighbors(e, x, size, to, maxDist);

            for (int i = 0; i < neighborCount; i++) {
                Node y = this.neighbors[i];
                float tentative_g_score = x.g + x.distanceTo(y);
                if (!y.inOpenSet() || tentative_g_score < y.g) {
                    y.cameFrom = x;
                    y.g = tentative_g_score;
                    y.h = y.distanceTo(to);
                    if (y.inOpenSet()) {
                        this.openSet.changeCost(y, y.g + y.h);
                    } else {
                        y.f = y.g + y.h;
                        this.openSet.insert(y);
                    }
                }
            }
        }

        return closest == from ? null : this.reconstruct_path(from, closest);
    }

    private int getNeighbors(Entity entity, Node pos, Node size, Node target, float maxDist) {
        int p = 0;
        byte jumpSize = 0;
        if (this.isFree(entity, pos.x, pos.y + 1, pos.z, size) == 1) {
            jumpSize = 1;
        }

        Node n = this.getNode(entity, pos.x, pos.y, pos.z + 1, size, jumpSize);
        Node w = this.getNode(entity, pos.x - 1, pos.y, pos.z, size, jumpSize);
        Node e = this.getNode(entity, pos.x + 1, pos.y, pos.z, size, jumpSize);
        Node s = this.getNode(entity, pos.x, pos.y, pos.z - 1, size, jumpSize);
        if (n != null && !n.closed && n.distanceTo(target) < maxDist) {
            this.neighbors[p++] = n;
        }

        if (w != null && !w.closed && w.distanceTo(target) < maxDist) {
            this.neighbors[p++] = w;
        }

        if (e != null && !e.closed && e.distanceTo(target) < maxDist) {
            this.neighbors[p++] = e;
        }

        if (s != null && !s.closed && s.distanceTo(target) < maxDist) {
            this.neighbors[p++] = s;
        }

        return p;
    }

    private Node getNode(Entity entity, int x, int y, int z, Node size, int jumpSize) {
        Node best = null;
        if (this.isFree(entity, x, y, z, size) == 1) {
            best = this.getNode(x, y, z);
        }

        if (best == null && jumpSize > 0 && this.isFree(entity, x, y + jumpSize, z, size) == 1) {
            best = this.getNode(x, y + jumpSize, z);
            y += jumpSize;
        }

        if (best != null) {
            int drop = 0;
            int cost = 0;

            while (y > 0 && (cost = this.isFree(entity, x, y - 1, z, size)) == 1) {
                if (++drop >= 4) {
                    return null;
                }

                if (--y > 0) {
                    best = this.getNode(x, y, z);
                }
            }

            if (cost == -2) {
                return null;
            }
        }

        return best;
    }

    private final Node getNode(int x, int y, int z) {
        int i = Node.createHash(x, y, z);
        Node it = this.nodes.get(i);
        if (it == null) {
            it = new Node(x, y, z);
            this.nodes.put(i, it);
        }

        return it;
    }

    private int isFree(Entity entity, int x, int y, int z, Node size) {
        for (int xx = x; xx < x + size.x; xx++) {
            for (int yy = y; yy < y + size.y; yy++) {
                for (int zz = z; zz < z + size.z; zz++) {
                    int tileId = this.level.getTile(xx, yy, zz);
                    if (tileId > 0) {
                        if (tileId != Tile.door_iron.id && tileId != Tile.door_wood.id) {
                            Material m = Tile.tiles[tileId].material;
                            if (m.blocksMotion()) {
                                return 0;
                            }

                            if (m == Material.water) {
                                return -1;
                            }

                            if (m == Material.lava) {
                                return -2;
                            }
                        } else {
                            int data = this.level.getData(xx, yy, zz);
                            if (!DoorTile.isOpen(data)) {
                                return 0;
                            }
                        }
                    }
                }
            }
        }

        return 1;
    }

    private Path reconstruct_path(Node from, Node to) {
        int count = 1;

        for (Node n = to; n.cameFrom != null; n = n.cameFrom) {
            count++;
        }

        Node[] nodes = new Node[count];
        Node fstNode = to;

        for (nodes[--count] = fstNode; fstNode.cameFrom != null; nodes[--count] = fstNode) {
            fstNode = fstNode.cameFrom;
        }

        return new Path(nodes);
    }
}
