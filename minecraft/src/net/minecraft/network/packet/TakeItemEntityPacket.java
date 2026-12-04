package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class TakeItemEntityPacket extends Packet {
    public int itemId;
    public int playerId;

    public void read(DataInputStream dis) throws IOException {
        this.itemId = dis.readInt();
        this.playerId = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.itemId);
        dos.writeInt(this.playerId);
    }

    public void handle(PacketListener listener) {
        listener.handleTakeItemEntity(this);
    }

    public int getEstimatedSize() {
        return 8;
    }
}
