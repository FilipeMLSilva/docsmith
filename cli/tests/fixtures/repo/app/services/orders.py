class Base:
    pass


class Order(Base):
    def __init__(self, lines):
        self.lines = lines

    def total(self):
        return sum(self.lines)


def place_order(lines):
    return Order(lines)
