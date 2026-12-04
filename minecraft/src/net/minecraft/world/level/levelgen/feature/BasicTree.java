package net.minecraft.world.level.levelgen.feature;

import java.util.Random;
import net.minecraft.world.level.Level;
import util.Mth;

public class BasicTree extends Feature {
    static final byte[] axisConversionArray = new byte[]{2, 0, 0, 1, 2, 1};
    Random rnd = new Random();
    Level thisLevel;
    int[] origin = new int[]{0, 0, 0};
    int height = 0;
    int trunkHeight;
    double trunkHeightScale = 0.618;
    double branchDensity = 1.0;
    double branchSlope = 0.381;
    double widthScale = 1.0;
    double foliageDensity = 1.0;
    int trunkWidth = 1;
    int heightVariance = 12;
    int foliageHeight = 4;
    int[][] foliageCoords;

    void prepare() {
        this.trunkHeight = (int)(this.height * this.trunkHeightScale);
        if (this.trunkHeight >= this.height) {
            this.trunkHeight = this.height - 1;
        }

        int clustersPerY = (int)(1.382 + Math.pow(this.foliageDensity * this.height / 13.0, 2.0));
        if (clustersPerY < 1) {
            clustersPerY = 1;
        }

        int[][] coords = new int[clustersPerY * this.height][4];
        int y = this.origin[1] + this.height - this.foliageHeight;
        int count = 1;
        int trunkTop = this.origin[1] + this.trunkHeight;
        int relativeY = y - this.origin[1];
        coords[0][0] = this.origin[0];
        coords[0][1] = y;
        coords[0][2] = this.origin[2];
        coords[0][3] = trunkTop;
        y--;

        while (relativeY >= 0) {
            int i = 0;
            float shape = this.treeShape(relativeY);
            if (shape < 0.0F) {
                y--;
                relativeY--;
            } else {
                double offs = 0.5;

                while (i < clustersPerY) {
                    double r = this.widthScale * (shape * (this.rnd.nextFloat() + 0.328));
                    double angle = this.rnd.nextFloat() * 2.0 * 3.14159;
                    int x = Mth.floor(r * Math.sin(angle) + this.origin[0] + offs);
                    int z = Mth.floor(r * Math.cos(angle) + this.origin[2] + offs);
                    int[] foliage = new int[]{x, y, z};
                    int[] foliageTop = new int[]{x, y + this.foliageHeight, z};
                    if (this.checkLine(foliage, foliageTop) == -1) {
                        int[] trunk = new int[]{this.origin[0], this.origin[1], this.origin[2]};
                        double dist = Math.sqrt(Math.pow(Math.abs(this.origin[0] - foliage[0]), 2.0) + Math.pow(Math.abs(this.origin[2] - foliage[2]), 2.0));
                        double drop = dist * this.branchSlope;
                        if (foliage[1] - drop > trunkTop) {
                            trunk[1] = trunkTop;
                        } else {
                            trunk[1] = (int)(foliage[1] - drop);
                        }

                        if (this.checkLine(trunk, foliage) == -1) {
                            coords[count][0] = x;
                            coords[count][1] = y;
                            coords[count][2] = z;
                            coords[count][3] = trunk[1];
                            count++;
                        }
                    }

                    i++;
                }

                y--;
                relativeY--;
            }
        }

        this.foliageCoords = new int[count][4];
        System.arraycopy(coords, 0, this.foliageCoords, 0, count);
    }

    void crossection(int x, int y, int z, float radius, byte axis, int tile) {
        int r = (int)(radius + 0.618);
        byte axis1 = axisConversionArray[axis];
        byte axis2 = axisConversionArray[axis + 3];
        int[] center = new int[]{x, y, z};
        int[] pos = new int[]{0, 0, 0};
        int i = -r;
        int j = -r;

        for (pos[axis] = center[axis]; i <= r; i++) {
            pos[axis1] = center[axis1] + i;
            j = -r;

            while (j <= r) {
                double dist = Math.sqrt(Math.pow(Math.abs(i) + 0.5, 2.0) + Math.pow(Math.abs(j) + 0.5, 2.0));
                if (dist > radius) {
                    j++;
                } else {
                    pos[axis2] = center[axis2] + j;
                    int tile2 = this.thisLevel.getTile(pos[0], pos[1], pos[2]);
                    if (tile2 != 0 && tile2 != 18) {
                        j++;
                    } else {
                        this.thisLevel.setTileNoUpdate(pos[0], pos[1], pos[2], tile);
                        j++;
                    }
                }
            }
        }
    }

    float treeShape(int y) {
        if (y < (float)this.height * 0.3) {
            return -1.618F;
        }

        float r = this.height / 2.0F;
        float dist = this.height / 2.0F - y;
        float length;
        if (dist == 0.0F) {
            length = r;
        } else if (Math.abs(dist) >= r) {
            length = 0.0F;
        } else {
            length = (float)Math.sqrt(Math.pow(Math.abs(r), 2.0) - Math.pow(Math.abs(dist), 2.0));
        }

        return length * 0.5F;
    }

    float foliageShape(int y) {
        if (y < 0 || y >= this.foliageHeight) {
            return -1.0F;
        } else {
            return y != 0 && y != this.foliageHeight - 1 ? 3.0F : 2.0F;
        }
    }

    void foliageCluster(int x, int y, int z) {
        int yy = y;

        for (int i = y + this.foliageHeight; yy < i; yy++) {
            float r = this.foliageShape(yy - y);
            this.crossection(x, yy, z, r, (byte)1, 18);
        }
    }

    void limb(int[] start, int[] end, int tile) {
        int[] delta = new int[]{0, 0, 0};
        byte i = 0;
        byte axis = 0;

        while (i < 3) {
            delta[i] = end[i] - start[i];
            if (Math.abs(delta[i]) > Math.abs(delta[axis])) {
                axis = i;
            }

            i++;
        }

        if (delta[axis] != 0) {
            byte axis1 = axisConversionArray[axis];
            byte axis2 = axisConversionArray[axis + 3];
            byte dir;
            if (delta[axis] > 0) {
                dir = 1;
            } else {
                dir = -1;
            }

            double slope1 = (double)delta[axis1] / delta[axis];
            double slope2 = (double)delta[axis2] / delta[axis];
            int[] pos = new int[]{0, 0, 0};
            int step = 0;

            for (int stop = delta[axis] + dir; step != stop; step += dir) {
                pos[axis] = Mth.floor(start[axis] + step + 0.5);
                pos[axis1] = Mth.floor(start[axis1] + step * slope1 + 0.5);
                pos[axis2] = Mth.floor(start[axis2] + step * slope2 + 0.5);
                this.thisLevel.setTileNoUpdate(pos[0], pos[1], pos[2], tile);
            }
        }
    }

    void makeFoliage() {
        int i = 0;

        for (int length = this.foliageCoords.length; i < length; i++) {
            int x = this.foliageCoords[i][0];
            int y = this.foliageCoords[i][1];
            int z = this.foliageCoords[i][2];
            this.foliageCluster(x, y, z);
        }
    }

    boolean trimBranches(int y) {
        return !(y < this.height * 0.2);
    }

    void makeTrunk() {
        int x = this.origin[0];
        int y0 = this.origin[1];
        int y1 = this.origin[1] + this.trunkHeight;
        int z = this.origin[2];
        int[] start = new int[]{x, y0, z};
        int[] end = new int[]{x, y1, z};
        this.limb(start, end, 17);
        if (this.trunkWidth == 2) {
            start[0]++;
            end[0]++;
            this.limb(start, end, 17);
            start[2]++;
            end[2]++;
            this.limb(start, end, 17);
            start[0] += -1;
            end[0] += -1;
            this.limb(start, end, 17);
        }
    }

    void makeBranches() {
        int i = 0;
        int length = this.foliageCoords.length;
        int[] start = new int[]{this.origin[0], this.origin[1], this.origin[2]};

        while (i < length) {
            int[] coord = this.foliageCoords[i];
            int[] end = new int[]{coord[0], coord[1], coord[2]};
            start[1] = coord[3];
            int y = start[1] - this.origin[1];
            if (this.trimBranches(y)) {
                this.limb(start, end, 17);
            }

            i++;
        }
    }

    int checkLine(int[] start, int[] end) {
        int[] delta = new int[]{0, 0, 0};
        byte i = 0;
        byte axis = 0;

        while (i < 3) {
            delta[i] = end[i] - start[i];
            if (Math.abs(delta[i]) > Math.abs(delta[axis])) {
                axis = i;
            }

            i++;
        }

        if (delta[axis] == 0) {
            return -1;
        }

        byte axis1 = axisConversionArray[axis];
        byte axis2 = axisConversionArray[axis + 3];
        byte dir;
        if (delta[axis] > 0) {
            dir = 1;
        } else {
            dir = -1;
        }

        double slope1 = (double)delta[axis1] / delta[axis];
        double slope2 = (double)delta[axis2] / delta[axis];
        int[] pos = new int[]{0, 0, 0};
        int step = 0;

        int stop;
        for (stop = delta[axis] + dir; step != stop; step += dir) {
            pos[axis] = start[axis] + step;
            pos[axis1] = Mth.floor(start[axis1] + step * slope1);
            pos[axis2] = Mth.floor(start[axis2] + step * slope2);
            int tile = this.thisLevel.getTile(pos[0], pos[1], pos[2]);
            if (tile != 0 && tile != 18) {
                break;
            }
        }

        return step == stop ? -1 : Math.abs(step);
    }

    boolean checkLocation() {
        int[] start = new int[]{this.origin[0], this.origin[1], this.origin[2]};
        int[] end = new int[]{this.origin[0], this.origin[1] + this.height - 1, this.origin[2]};
        int tile = this.thisLevel.getTile(this.origin[0], this.origin[1] - 1, this.origin[2]);
        if (tile != 2 && tile != 3) {
            return false;
        }

        int length = this.checkLine(start, end);
        if (length == -1) {
            return true;
        }

        if (length < 6) {
            return false;
        }

        this.height = length;
        return true;
    }

    public void init(double v1, double v2, double v3) {
        this.heightVariance = (int)(v1 * 12.0);
        if (v1 > 0.5) {
            this.foliageHeight = 5;
        }

        this.widthScale = v2;
        this.foliageDensity = v3;
    }

    public boolean place(Level level, Random random, int x, int y, int z) {
        this.thisLevel = level;
        long seed = random.nextLong();
        this.rnd.setSeed(seed);
        this.origin[0] = x;
        this.origin[1] = y;
        this.origin[2] = z;
        if (this.height == 0) {
            this.height = 5 + this.rnd.nextInt(this.heightVariance);
        }

        if (!this.checkLocation()) {
            return false;
        }

        this.prepare();
        this.makeFoliage();
        this.makeTrunk();
        this.makeBranches();
        return true;
    }
}
