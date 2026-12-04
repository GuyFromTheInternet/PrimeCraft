package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.zip.DataFormatException;
import java.util.zip.Inflater;

public class BlockRegionUpdatePacket extends Packet {
    public int x;
    public int y;
    public int z;
    public int xs;
    public int ys;
    public int zs;
    public byte[] buffer;
    private int size;

    public BlockRegionUpdatePacket() {
        this.shouldDelay = true;
    }

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readInt();
        this.y = dis.readShort();
        this.z = dis.readInt();
        this.xs = dis.read() + 1;
        this.ys = dis.read() + 1;
        this.zs = dis.read() + 1;
        this.size = dis.readInt();
        byte[] compressed = new byte[this.size];
        dis.readFully(compressed);
        this.buffer = new byte[this.xs * this.ys * this.zs * 5 / 2];
        Inflater inflater = new Inflater();
        inflater.setInput(compressed);

        try {
            inflater.inflate(this.buffer);
        } catch (DataFormatException e) {
            throw new IOException("Bad compressed data format");
        } finally {
            inflater.end();
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.x);
        dos.writeShort(this.y);
        dos.writeInt(this.z);
        dos.write(this.xs - 1);
        dos.write(this.ys - 1);
        dos.write(this.zs - 1);
        dos.writeInt(this.size);
        dos.write(this.buffer, 0, this.size);
    }

    public void handle(PacketListener listener) {
        listener.handleBlockRegionUpdate(this);
    }

    public int getEstimatedSize() {
        return 17 + this.size;
    }
}
