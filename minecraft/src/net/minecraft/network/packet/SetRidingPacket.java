package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetRidingPacket extends Packet {
    public int riderId;
    public int riddenId;

    public int getEstimatedSize() {
        return 8;
    }

    public void read(DataInputStream dis) throws IOException {
        this.riderId = dis.readInt();
        this.riddenId = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.riderId);
        dos.writeInt(this.riddenId);
    }

    public void handle(PacketListener listener) {
        listener.handleRidePacket(this);
    }
}
