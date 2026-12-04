package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ChunkTilesUpdatePacket extends Packet {
    public int xc;
    public int zc;
    public short[] positions;
    public byte[] blocks;
    public byte[] data;
    public int count;

    public ChunkTilesUpdatePacket() {
        this.shouldDelay = true;
    }

    public void read(DataInputStream dis) throws IOException {
        this.xc = dis.readInt();
        this.zc = dis.readInt();
        this.count = dis.readShort() & '\uffff';
        this.positions = new short[this.count];
        this.blocks = new byte[this.count];
        this.data = new byte[this.count];

        for (int i = 0; i < this.count; i++) {
            this.positions[i] = dis.readShort();
        }

        dis.readFully(this.blocks);
        dis.readFully(this.data);
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.xc);
        dos.writeInt(this.zc);
        dos.writeShort((short)this.count);

        for (int i = 0; i < this.count; i++) {
            dos.writeShort(this.positions[i]);
        }

        dos.write(this.blocks);
        dos.write(this.data);
    }

    public void handle(PacketListener listener) {
        listener.handleChunkTilesUpdate(this);
    }

    public int getEstimatedSize() {
        return 10 + this.count * 4;
    }
}
